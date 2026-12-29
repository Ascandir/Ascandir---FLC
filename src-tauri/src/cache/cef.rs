//! CEF (Linux and macOS): a scheme handler factory for http and https is asked before every
//! request. Returning nothing makes CEF load from the network as usual.

use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::sync::{Arc, Mutex};

use cef::*;
use flc_cache::{Body, Cache, Request as CacheRequest, Response as CacheResponse};
use tauri::WebviewWindow;

use super::Hosts;

/// Every window has a request context of its own, which is where the factories have to go.
pub fn connect(window: &WebviewWindow, cache: &Arc<Cache>, hosts: &Hosts) -> tauri::Result<()> {
    let (cache, hosts) = (cache.clone(), hosts.clone());
    window.with_webview(move |webview| {
        let context = webview
            .downcast_ref::<tauri_runtime_cef::Webview>()
            .and_then(|webview| webview.browser().host())
            .and_then(|host| host.request_context());
        for scheme in ["http", "https"] {
            let mut factory = CacheHandlerFactory::new(cache.clone(), hosts.clone());
            let done = context.as_ref().is_some_and(|context| {
                context.register_scheme_handler_factory(
                    Some(&scheme.into()),
                    None,
                    Some(&mut factory),
                ) != 0
            });
            if !done {
                eprintln!("The file cache is not available for {scheme}");
            }
        }
    })
}

fn header(request: &Request, name: &str) -> Option<String> {
    let value = CefString::from(&request.header_by_name(Some(&name.into()))).to_string();
    (!value.is_empty()).then_some(value)
}

fn body(request: &Request) -> Vec<u8> {
    let mut bytes = Vec::new();
    let Some(data) = request.post_data() else {
        return bytes;
    };
    let mut elements = vec![None; data.element_count()];
    data.elements(Some(&mut elements));
    for element in elements.into_iter().flatten() {
        let start = bytes.len();
        bytes.resize(start + element.bytes_count(), 0);
        let copied = element.bytes(bytes.len() - start, bytes[start..].as_mut_ptr());
        bytes.truncate(start + copied);
    }
    bytes
}

fn answer(cache: &Cache, request: &Request) -> Option<CacheResponse> {
    let skip = sys::cef_urlrequest_flags_t::UR_FLAG_SKIP_CACHE.0
        | sys::cef_urlrequest_flags_t::UR_FLAG_DISABLE_CACHE.0;
    cache.handle(&CacheRequest {
        method: &CefString::from(&request.method()).to_string(),
        url: &CefString::from(&request.url()).to_string(),
        is_page: request.resource_type() == ResourceType::MAIN_FRAME,
        skip_cache: request.flags() as u32 & skip as u32 != 0,
        max_body: None,
        header: &|name| header(request, name),
        body: &|| body(request),
    })
}

wrap_scheme_handler_factory! {
    struct CacheHandlerFactory {
        cache: Arc<Cache>,
        hosts: Hosts,
    }

    impl SchemeHandlerFactory {
        fn create(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _scheme_name: Option<&CefString>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            // Without a browser it is a service worker, which does its own caching.
            browser?;
            let request = request?;
            let url = CefString::from(&request.url()).to_string();
            if !self.hosts.contains(&url) {
                return None;
            }
            // Commands may write megabytes, so they wait for `open`, which is allowed to block.
            // Everything else has to be decided here: later there is no way back to the network.
            let response = if Cache::is_command(&url) {
                None
            } else {
                Some(Answer::new(answer(&self.cache, request)?))
            };
            Some(CacheHandler::new(self.cache.clone(), Arc::new(Mutex::new(response))))
        }
    }
}

enum Source {
    Bytes(Cursor<Vec<u8>>),
    File(std::io::Take<File>),
}

struct Answer {
    status: u16,
    headers: Vec<(&'static str, String)>,
    length: u64,
    /// Where the body starts within the file, until CEF skips there itself.
    offset: u64,
    source: Source,
}

impl Answer {
    fn new(response: CacheResponse) -> Self {
        Self {
            length: response.length(),
            status: response.status,
            headers: response.headers,
            offset: response.offset,
            source: match response.body {
                Body::Bytes(bytes) => Source::Bytes(Cursor::new(bytes)),
                Body::File { file, length } => Source::File(file.take(length)),
            },
        }
    }

    fn read(&mut self, target: &mut [u8]) -> std::io::Result<usize> {
        match &mut self.source {
            Source::Bytes(bytes) => bytes.read(target),
            Source::File(file) => file.read(target),
        }
    }

    fn skip(&mut self, count: u64) -> std::io::Result<()> {
        // For range requests CEF skips to the start of the range, where the body begins already.
        if self.offset == count {
            self.offset = 0;
            return Ok(());
        }
        match &mut self.source {
            Source::Bytes(bytes) => bytes.set_position(bytes.position() + count),
            Source::File(file) => {
                file.get_mut().seek(SeekFrom::Current(count as i64))?;
                file.set_limit(file.limit().saturating_sub(count));
            }
        }
        Ok(())
    }
}

wrap_resource_handler! {
    struct CacheHandler {
        cache: Arc<Cache>,
        answer: Arc<Mutex<Option<Answer>>>,
    }

    impl ResourceHandler {
        fn open(
            &self,
            request: Option<&mut Request>,
            handle_request: Option<&mut ::std::os::raw::c_int>,
            _callback: Option<&mut Callback>,
        ) -> ::std::os::raw::c_int {
            if let Some(handle_request) = handle_request {
                *handle_request = 1;
            }
            let Ok(mut current) = self.answer.lock() else { return 0 };
            if current.is_none() {
                *current = request.and_then(|request| answer(&self.cache, request)).map(Answer::new);
            }
            current.is_some().into()
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            let Ok(current) = self.answer.lock() else { return };
            let (Some(response), Some(answer)) = (response, current.as_ref()) else { return };
            response.set_status(answer.status.into());
            for (name, value) in &answer.headers {
                response.set_header_by_name(Some(&(*name).into()), Some(&value.as_str().into()), 1);
                if *name == "Content-Type" {
                    let mut parts = value.split(';').map(str::trim);
                    response.set_mime_type(Some(&parts.next().unwrap_or_default().into()));
                    if let Some(charset) = parts.find_map(|part| part.strip_prefix("charset=")) {
                        response.set_charset(Some(&charset.into()));
                    }
                }
            }
            if let Some(length) = response_length {
                *length = answer.length as i64;
            }
        }

        fn skip(
            &self,
            bytes_to_skip: i64,
            bytes_skipped: Option<&mut i64>,
            _callback: Option<&mut ResourceSkipCallback>,
        ) -> ::std::os::raw::c_int {
            let Some(bytes_skipped) = bytes_skipped else { return 0 };
            let skipped = self.answer.lock().ok().is_some_and(|mut current| {
                current.as_mut().is_some_and(|answer| answer.skip(bytes_to_skip as u64).is_ok())
            });
            // -2 is `ERR_FAILED`.
            *bytes_skipped = if skipped { bytes_to_skip } else { -2 };
            skipped.into()
        }

        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: ::std::os::raw::c_int,
            bytes_read: Option<&mut ::std::os::raw::c_int>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> ::std::os::raw::c_int {
            let Some(bytes_read) = bytes_read else { return 0 };
            *bytes_read = 0;
            let Ok(length) = usize::try_from(bytes_to_read) else { return 0 };
            if data_out.is_null() || length == 0 {
                return 0;
            }
            // SAFETY: CEF provides a buffer of `bytes_to_read` bytes for the duration of the call.
            let target = unsafe { std::slice::from_raw_parts_mut(data_out, length) };
            let Ok(mut current) = self.answer.lock() else { return 0 };
            match current.as_mut().map(|answer| answer.read(target)) {
                // Zero bytes and 0 mean "complete".
                Some(Ok(count)) => {
                    *bytes_read = count as _;
                    (count > 0).into()
                }
                _ => {
                    *bytes_read = -2;
                    0
                }
            }
        }
    }
}
