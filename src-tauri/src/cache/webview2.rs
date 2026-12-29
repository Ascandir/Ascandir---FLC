//! WebView2 (Windows): `WebResourceRequested` is raised before every request to the opened
//! servers. Setting no response makes WebView2 load from the network as usual.

use std::io::Read;
use std::sync::Arc;

use flc_cache::{Body, Cache, Request, Response};
use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
    ICoreWebView2, ICoreWebView2_2, ICoreWebView2Controller, ICoreWebView2WebResourceRequest,
    ICoreWebView2WebResourceRequestedEventArgs,
};
use webview2_com::{WebResourceRequestedEventHandler, take_pwstr};
use windows::Win32::System::Com::IStream;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows_core::{BOOL, HSTRING, Interface, PWSTR, Result, w};

use super::Hosts;

/// Responses are handed over in memory. Longer videos are requested in parts anyway, and the rest
/// is left to the network.
const MAX_BODY: u64 = 48 * 1024 * 1024;

pub fn connect(window: &WebviewWindow, cache: &Arc<Cache>, hosts: &Hosts) -> tauri::Result<()> {
    let (cache, hosts) = (cache.clone(), hosts.clone());
    window.with_webview(move |webview| {
        let Some(webview) = webview.downcast_ref::<tauri_runtime_wry::Webview>() else {
            return;
        };
        if let Err(error) = register(&webview.controller(), cache, hosts) {
            eprintln!("The file cache is not available: {error}");
        }
    })
}

fn register(controller: &ICoreWebView2Controller, cache: Arc<Cache>, hosts: Hosts) -> Result<()> {
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |webview, args| {
        if let (Some(webview), Some(args)) = (webview, args) {
            answer(&webview, &args, &cache, &hosts)?;
        }
        Ok(())
    }));
    unsafe {
        let webview = controller.CoreWebView2()?;
        for filter in [w!("http://*"), w!("https://*")] {
            webview.AddWebResourceRequestedFilter(filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        }
        webview.add_WebResourceRequested(&handler, &mut Default::default())
    }
}

fn answer(
    webview: &ICoreWebView2,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
    cache: &Cache,
    hosts: &Hosts,
) -> Result<()> {
    unsafe {
        let request = args.Request()?;
        let mut url = PWSTR::null();
        request.Uri(&mut url)?;
        let url = take_pwstr(url);
        if !hosts.contains(&url) {
            return Ok(());
        }
        let mut method = PWSTR::null();
        request.Method(&mut method)?;
        let mut context = Default::default();
        args.ResourceContext(&mut context)?;

        let response = cache.handle(&Request {
            method: &take_pwstr(method),
            url: &url,
            is_page: context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
            // A forced reload shows in the headers here.
            skip_cache: false,
            max_body: Some(MAX_BODY),
            header: &|name| header(&request, name),
            body: &|| body(&request),
        });
        let Some(response) = response else {
            return Ok(());
        };
        let headers: Vec<_> = response
            .headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}"))
            .collect();
        let status = response.status;
        // Unreadable: nothing was promised yet, so the server can still answer.
        let Some(bytes) = read(response) else {
            return Ok(());
        };
        let stream = SHCreateMemStream(Some(&bytes));
        let response = webview
            .cast::<ICoreWebView2_2>()?
            .Environment()?
            .CreateWebResourceResponse(
                stream.as_ref(),
                status.into(),
                w!("OK"),
                &HSTRING::from(headers.join("\r\n")),
            )?;
        args.SetResponse(&response)
    }
}

fn header(request: &ICoreWebView2WebResourceRequest, name: &str) -> Option<String> {
    unsafe {
        let headers = request.Headers().ok()?;
        let name = HSTRING::from(name);
        let mut exists = BOOL::default();
        headers.Contains(&name, &mut exists).ok()?;
        if !exists.as_bool() {
            return None;
        }
        let mut value = PWSTR::null();
        headers.GetHeader(&name, &mut value).ok()?;
        Some(take_pwstr(value))
    }
}

fn body(request: &ICoreWebView2WebResourceRequest) -> Vec<u8> {
    let mut bytes = Vec::new();
    // Fails for requests without a body.
    let Ok(stream) = (unsafe { request.Content() }) else {
        return bytes;
    };
    read_stream(&stream, &mut bytes);
    bytes
}

fn read_stream(stream: &IStream, bytes: &mut Vec<u8>) {
    let mut part = vec![0u8; 256 * 1024];
    loop {
        let mut count = 0u32;
        let result = unsafe {
            stream.Read(
                part.as_mut_ptr().cast(),
                part.len() as u32,
                Some(&mut count),
            )
        };
        if result.is_err() || count == 0 {
            return;
        }
        bytes.extend_from_slice(&part[..count as usize]);
    }
}

fn read(response: Response) -> Option<Vec<u8>> {
    match response.body {
        Body::Bytes(bytes) => Some(bytes),
        Body::File { file, length } => {
            let mut bytes = Vec::with_capacity(length as usize);
            file.take(length).read_to_end(&mut bytes).ok()?;
            (bytes.len() as u64 == length).then_some(bytes)
        }
    }
}
