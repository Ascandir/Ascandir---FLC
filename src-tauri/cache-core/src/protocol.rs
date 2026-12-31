use std::fs::File;
use std::io::{Seek, SeekFrom};

use serde::Deserialize;
use serde_json::json;
use url::Url;

use crate::store::{Cache, Entry, Kind, World, key_of, kind_of, now, origin_of};

/// Proves that a request to `/__flc/` comes from FLC's own script, not from the page.
pub const TOKEN_HEADER: &str = "x-flc-token";
/// Marks requests of FLC's own script that have to reach the server.
const BYPASS_HEADER: &str = "x-flc-bypass";
const PREFIX: &str = "/__flc/";
const MEDIA_MAX_AGE_USED: u64 = 10 * 60 * 1000;
const MEDIA_MAX_AGE_WORLD: u64 = 24 * 60 * 60 * 1000;

pub struct Request<'a> {
    pub method: &'a str,
    pub url: &'a str,
    /// The page itself, as opposed to the files it loads.
    pub is_page: bool,
    /// The user forced a reload without cache.
    pub skip_cache: bool,
    /// The most bytes one response may hold, for browsers that need all of it in memory.
    pub max_body: Option<u64>,
    pub header: &'a dyn Fn(&str) -> Option<String>,
    pub body: &'a dyn Fn() -> Vec<u8>,
}

pub enum Body {
    Bytes(Vec<u8>),
    /// Send `length` bytes from the file's current position.
    File {
        file: File,
        length: u64,
    },
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Body,
    /// First byte of the file that `body` starts with, for range requests.
    pub offset: u64,
}

impl Response {
    pub fn length(&self) -> u64 {
        match &self.body {
            Body::Bytes(bytes) => bytes.len() as u64,
            Body::File { length, .. } => *length,
        }
    }

    fn json(status: u16, value: serde_json::Value) -> Self {
        Self {
            status,
            headers: vec![
                ("Content-Type", "application/json".into()),
                ("Cache-Control", "no-store".into()),
            ],
            body: Body::Bytes(value.to_string().into_bytes()),
            offset: 0,
        }
    }
}

#[derive(Deserialize)]
struct Plan {
    /// Files the page has loaded.
    #[serde(default)]
    used: Vec<String>,
    /// Files the world refers to.
    #[serde(default)]
    world: Vec<String>,
}

#[derive(Deserialize)]
struct Description {
    id: Option<String>,
    title: Option<String>,
    cover: Option<String>,
}

#[derive(Deserialize)]
struct Verified {
    #[serde(default)]
    fresh: Vec<String>,
    #[serde(default)]
    gone: Vec<String>,
}

#[derive(Deserialize)]
struct Upload {
    id: String,
    first: bool,
    /// Present with the last part.
    done: Option<Done>,
}

#[derive(Deserialize)]
struct Done {
    url: String,
    size: u64,
    #[serde(rename = "type")]
    content_type: String,
    etag: Option<String>,
    modified: Option<String>,
}

impl Cache {
    /// Whether this is a message of FLC's own script, which may write to disk.
    pub fn is_command(url: &str) -> bool {
        Url::parse(url).is_ok_and(|url| url.path().starts_with(PREFIX))
    }

    /// Answers a request, or returns `None` if it has to go to the server.
    pub fn handle(&self, request: &Request) -> Option<Response> {
        let url = Url::parse(request.url).ok()?;
        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }
        // Commands never reach the server, not even while the cache is off.
        if let Some(command) = url.path().strip_prefix(PREFIX) {
            return Some(self.command(&url, command, request));
        }
        if request.method == "POST" && url.path().ends_with("/upload") {
            self.expire_media(&origin_of(&url));
        }
        if !self.is_enabled() || request.method != "GET" {
            return None;
        }
        if request.is_page {
            // Every page but the game itself, most of all the login page: modules may have been
            // updated since the last visit.
            if kind_of(&url).is_none() && !url.path().trim_end_matches('/').ends_with("/game") {
                self.expire_code(&origin_of(&url));
            }
            return None;
        }
        if request.skip_cache
            || (request.header)(BYPASS_HEADER).is_some()
            || (request.header)("cache-control").is_some_and(|value| value.contains("no-cache"))
        {
            return None;
        }

        let (entry, file) = self.lookup(&url)?;
        file_response(entry, file, (request.header)("range"), request.max_body)
    }

    fn command(&self, url: &Url, command: &str, request: &Request) -> Response {
        let token = (request.header)(TOKEN_HEADER);
        if request.method != "POST" || token.as_deref() != Some(self.token.as_str()) {
            return Response::json(403, json!({}));
        }
        let origin = origin_of(url);
        let result = match command {
            "code" => Ok(self.code_to_check(&origin)),
            "plan" => parse(request).map(|plan| self.plan(&origin, url, plan)),
            "verified" => parse(request).map(|verified: Verified| {
                self.mark_verified(&origin, &keys(url, &verified.fresh), now());
                self.remove(&origin, &keys(url, &verified.gone));
                json!({})
            }),
            "world" => parse(request).map(|world: Description| {
                let short = |text: &String| text.chars().count() <= 200;
                let cover = world.cover.and_then(|cover| same_origin(url, &cover));
                let description = World {
                    title: world.title.filter(short),
                    cover: cover.map(|cover| key_of(&cover)),
                };
                self.describe(&origin, world.id.filter(short), description);
                json!({})
            }),
            "put" => self.put(url, &origin, request),
            _ => Err("unknown command".to_string()),
        };
        match result {
            Ok(value) => Response::json(200, value),
            Err(error) => Response::json(400, json!({ "error": error })),
        }
    }

    /// All known code, for the check on the login page.
    fn code_to_check(&self, origin: &str) -> serde_json::Value {
        let check: Vec<_> = self
            .entries(origin, Kind::Code)
            .into_iter()
            .map(|(key, entry)| check_item(&key, &entry))
            .collect();
        json!({ "check": check })
    }

    fn plan(&self, origin: &str, base: &Url, plan: Plan) -> serde_json::Value {
        let mut fetch_used = Vec::new();
        let mut fetch_world = Vec::new();
        let mut check = Vec::new();
        for (urls, max_age, fetch) in [
            (plan.used, MEDIA_MAX_AGE_USED, &mut fetch_used),
            (plan.world, MEDIA_MAX_AGE_WORLD, &mut fetch_world),
        ] {
            for url in urls {
                let Some(url) = same_origin(base, &url) else {
                    continue;
                };
                if kind_of(&url).is_none() {
                    continue;
                }
                match self.peek(&url, max_age) {
                    None => fetch.push(key_of(&url)),
                    Some((entry, true)) => check.push(check_item(&key_of(&url), &entry)),
                    Some((_, false)) => {}
                }
            }
        }
        // Loading a world that doesn't fit would push out the files used most recently.
        let room = self.has_room();
        if !room {
            fetch_world.clear();
        }
        let bytes = self
            .stats()
            .iter()
            .find(|stats| stats.origin == origin)
            .map_or(0, |stats| stats.bytes);
        json!({ "used": fetch_used, "world": fetch_world, "check": check, "full": !room, "bytes": bytes })
    }

    fn put(
        &self,
        base: &Url,
        origin: &str,
        request: &Request,
    ) -> Result<serde_json::Value, String> {
        let meta = (request.header)("x-flc-meta").ok_or("missing metadata")?;
        // Percent-encoded, as headers can't carry every file name.
        let meta = Url::parse(&format!("flc:/?{meta}"))
            .ok()
            .and_then(|url| url.query_pairs().next().map(|(meta, _)| meta.into_owned()))
            .ok_or("unreadable metadata")?;
        let upload: Upload = serde_json::from_str(&meta).map_err(|error| error.to_string())?;
        if upload.id.is_empty() || !upload.id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err("invalid upload".into());
        }

        let stored = self
            .append(origin, &upload.id, upload.first, &(request.body)())
            .map_err(|error| error.to_string());
        let result = stored.and_then(|()| {
            let Some(done) = upload.done else {
                return Ok(true);
            };
            let url = same_origin(base, &done.url).ok_or("foreign URL")?;
            kind_of(&url).ok_or("not a cacheable file")?;
            let entry = Entry {
                size: done.size,
                content_type: done.content_type,
                etag: done.etag,
                last_modified: done.modified,
                verified_at: now(),
                ..Entry::default()
            };
            self.commit(&url, &upload.id, entry)
                .map_err(|error| error.to_string())
        });
        if result.is_err() {
            self.abort(origin, &upload.id);
        }
        result.map(|changed| json!({ "changed": changed }))
    }
}

fn parse<T: serde::de::DeserializeOwned>(request: &Request) -> Result<T, String> {
    serde_json::from_slice(&(request.body)()).map_err(|error| error.to_string())
}

fn same_origin(base: &Url, url: &str) -> Option<Url> {
    base.join(url)
        .ok()
        .filter(|url| url.origin() == base.origin())
}

fn keys(base: &Url, urls: &[String]) -> Vec<String> {
    urls.iter()
        .filter_map(|url| same_origin(base, url))
        .map(|url| key_of(&url))
        .collect()
}

fn check_item(key: &str, entry: &Entry) -> serde_json::Value {
    json!({ "url": key, "etag": entry.etag, "modified": entry.last_modified })
}

fn file_response(
    entry: Entry,
    mut file: File,
    range: Option<String>,
    max_body: Option<u64>,
) -> Option<Response> {
    let max_body = max_body.unwrap_or(u64::MAX);
    if range.is_none() && entry.size > max_body {
        return None;
    }
    let mut headers = vec![
        ("Content-Type", entry.content_type),
        ("Accept-Ranges", "bytes".to_string()),
        ("Cache-Control", "no-cache".to_string()),
        ("X-FLC-Cache", "hit".to_string()),
    ];
    headers.extend(entry.etag.map(|etag| ("ETag", etag)));
    headers.extend(
        entry
            .last_modified
            .map(|modified| ("Last-Modified", modified)),
    );

    let (status, start, length) = match range {
        None => (200, 0, entry.size),
        Some(range) => {
            // Anything unusual (several ranges, beyond the end) is left to the server.
            let (start, end) = parse_range(&range, entry.size)?;
            // A shorter part than asked for is allowed, the browser requests the rest afterwards.
            let end = end.min(start.saturating_add(max_body - 1));
            headers.push((
                "Content-Range",
                format!("bytes {start}-{end}/{}", entry.size),
            ));
            (206, start, end - start + 1)
        }
    };
    headers.push(("Content-Length", length.to_string()));
    file.seek(SeekFrom::Start(start)).ok()?;
    Some(Response {
        status,
        headers,
        body: Body::File { file, length },
        offset: start,
    })
}

/// Reads `bytes=start-end`, `bytes=start-` and `bytes=-last` as an inclusive range.
fn parse_range(range: &str, size: u64) -> Option<(u64, u64)> {
    let (start, end) = range.trim().strip_prefix("bytes=")?.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (start, end) = match (start.trim(), end.trim()) {
        ("", suffix) => (
            size.saturating_sub(suffix.parse().ok().filter(|n| *n > 0)?),
            last,
        ),
        (start, "") => (start.parse().ok()?, last),
        (start, end) => (start.parse().ok()?, end.parse::<u64>().ok()?.min(last)),
    };
    (start <= end).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::parse_range;

    #[test]
    fn ranges() {
        assert_eq!(parse_range("bytes=0-", 10), Some((0, 9)));
        assert_eq!(parse_range("bytes=2-4", 10), Some((2, 4)));
        assert_eq!(parse_range("bytes=2-99", 10), Some((2, 9)));
        assert_eq!(parse_range("bytes=-3", 10), Some((7, 9)));
        assert_eq!(parse_range("bytes=10-", 10), None);
        assert_eq!(parse_range("bytes=0-1,3-4", 10), None);
        assert_eq!(parse_range("bytes=0-", 0), None);
        assert_eq!(parse_range("bytes=-0", 10), None);
    }
}
