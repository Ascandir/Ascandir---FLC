use std::io::Read;
use std::path::{Path, PathBuf};

use flc_cache::{Body, Cache, Request, Response};

const HOST: &str = "https://foundry.example";

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("flc-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn send(
    cache: &Cache,
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Option<Response> {
    cache.handle(&Request {
        method,
        url,
        is_page: false,
        skip_cache: false,
        max_body: None,
        header: &|name| {
            headers
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        },
        body: &|| body.to_vec(),
    })
}

fn get(cache: &Cache, path: &str) -> Option<Vec<u8>> {
    send(cache, "GET", &format!("{HOST}{path}"), &[], b"").map(read)
}

fn read(response: Response) -> Vec<u8> {
    match response.body {
        Body::Bytes(bytes) => bytes,
        Body::File { file, length } => {
            let mut bytes = Vec::new();
            file.take(length).read_to_end(&mut bytes).unwrap();
            bytes
        }
    }
}

fn page(cache: &Cache, path: &str) {
    let response = cache.handle(&Request {
        method: "GET",
        url: &format!("{HOST}{path}"),
        is_page: true,
        skip_cache: false,
        max_body: None,
        header: &|_| None,
        body: &Vec::new,
    });
    assert!(response.is_none(), "pages always come from the server");
}

fn encode(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

fn put(cache: &Cache, path: &str, bytes: &[u8]) -> u16 {
    let meta = encode(&format!(
        r#"{{"id":"abc1","first":true,"done":{{"url":"{path}","size":{},"type":"text/plain","etag":"W/\"1\"","modified":null}}}}"#,
        bytes.len()
    ));
    let headers = [("x-flc-token", "secret"), ("x-flc-meta", &meta)];
    send(cache, "POST", &format!("{HOST}/__flc/put"), &headers, bytes)
        .unwrap()
        .status
}

fn command(cache: &Cache, name: &str, body: &str) -> serde_json::Value {
    let url = format!("{HOST}/__flc/{name}");
    let response = send(
        cache,
        "POST",
        &url,
        &[("x-flc-token", "secret")],
        body.as_bytes(),
    )
    .unwrap();
    assert_eq!(response.status, 200);
    serde_json::from_slice(&read(response)).unwrap()
}

fn files(root: &Path) -> usize {
    std::fs::read_dir(root)
        .unwrap()
        .flat_map(|dir| std::fs::read_dir(dir.unwrap().path().join("files")).unwrap())
        .count()
}

#[test]
fn code_waits_for_a_check_after_the_login_page() {
    let dir = Dir::new("code");
    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    assert_eq!(put(&cache, "/modules/a/a.js", b"one"), 200);
    assert_eq!(put(&cache, "/worlds/w/map.webp", b"map"), 200);
    assert_eq!(get(&cache, "/modules/a/a.js").unwrap(), b"one");

    page(&cache, "/game");
    assert!(
        get(&cache, "/modules/a/a.js").is_some(),
        "reloading the game keeps the check"
    );

    page(&cache, "/join");
    assert!(get(&cache, "/modules/a/a.js").is_none());
    assert_eq!(get(&cache, "/worlds/w/map.webp").unwrap(), b"map");

    let check = command(&cache, "code", "{}");
    assert_eq!(check["check"].as_array().unwrap().len(), 1);
    assert_eq!(check["check"][0]["etag"], "W/\"1\"");
    std::thread::sleep(std::time::Duration::from_millis(5));
    command(&cache, "verified", r#"{"fresh":["/modules/a/a.js"]}"#);
    assert_eq!(get(&cache, "/modules/a/a.js").unwrap(), b"one");

    command(&cache, "verified", r#"{"gone":["/modules/a/a.js"]}"#);
    assert!(get(&cache, "/modules/a/a.js").is_none());
}

#[test]
fn survives_a_restart_and_checks_code_again() {
    let dir = Dir::new("restart");
    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    put(&cache, "/a.js", b"code");
    put(&cache, "/karte%20gro%C3%9F.webp?v=2", b"map");
    cache.flush();
    drop(cache);
    std::thread::sleep(std::time::Duration::from_millis(5));

    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    assert_eq!(get(&cache, "/karte groß.webp?v=2").unwrap(), b"map");
    assert!(get(&cache, "/karte groß.webp").is_none());
    assert!(get(&cache, "/a.js").is_none());
}

#[test]
fn only_the_own_script_may_change_the_cache() {
    let dir = Dir::new("token");
    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    for headers in [&[][..], &[("x-flc-token", "guess")][..]] {
        let url = format!("{HOST}/__flc/code");
        assert_eq!(
            send(&cache, "POST", &url, headers, b"{}").unwrap().status,
            403
        );
    }
    assert_eq!(put(&cache, "https://other.example/a.png", b"x"), 400);
    assert_eq!(put(&cache, "/game", b"x"), 400);
    assert!(cache.stats().is_empty());
}

#[test]
fn never_answers_what_belongs_to_the_server() {
    let dir = Dir::new("server");
    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    put(&cache, "/a.png", b"x");
    let url = format!("{HOST}/a.png");
    assert!(send(&cache, "POST", &url, &[], b"").is_none());
    assert!(send(&cache, "GET", &url, &[("x-flc-bypass", "1")], b"").is_none());
    assert!(send(&cache, "GET", &url, &[("cache-control", "no-cache")], b"").is_none());
    assert!(send(&cache, "GET", "http://foundry.example/a.png", &[], b"").is_none());
    assert!(
        send(
            &cache,
            "GET",
            "https://foundry.example:8443/a.png",
            &[],
            b""
        )
        .is_none()
    );
    cache.set_enabled(false);
    assert!(get(&cache, "/a.png").is_none());
}

#[test]
fn answers_ranges() {
    let dir = Dir::new("range");
    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    put(&cache, "/a.webm", b"0123456789");
    let url = format!("{HOST}/a.webm");
    let response = send(&cache, "GET", &url, &[("range", "bytes=3-5")], b"").unwrap();
    assert_eq!((response.status, response.offset), (206, 3));
    assert!(
        response
            .headers
            .contains(&("Content-Range", "bytes 3-5/10".into()))
    );
    assert_eq!(read(response), b"345");

    let limited = |range: Option<&'static str>| {
        cache.handle(&Request {
            method: "GET",
            url: &url,
            is_page: false,
            skip_cache: false,
            max_body: Some(4),
            header: &|name| range.filter(|_| name == "range").map(str::to_string),
            body: &Vec::new,
        })
    };
    assert!(limited(None).is_none(), "too large to be answered at once");
    let part = limited(Some("bytes=2-")).unwrap();
    assert!(
        part.headers
            .contains(&("Content-Range", "bytes 2-5/10".into()))
    );
    assert_eq!(read(part), b"2345");
}

#[test]
fn replaces_limits_and_clears() {
    let dir = Dir::new("limit");
    let cache = Cache::open(&dir.0, "secret", 1000);
    put(&cache, "/a.png", &[1; 400]);
    put(&cache, "/a.png", &[2; 400]);
    assert_eq!(files(&dir.0), 1, "the old version is deleted");
    std::thread::sleep(std::time::Duration::from_millis(5));
    put(&cache, "/b.png", &[3; 400]);
    std::thread::sleep(std::time::Duration::from_millis(5));
    get(&cache, "/a.png").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    put(&cache, "/c.png", &[4; 400]);
    assert!(get(&cache, "/b.png").is_none(), "used the longest time ago");
    assert!(get(&cache, "/a.png").is_some() && get(&cache, "/c.png").is_some());

    let plan = command(
        &cache,
        "plan",
        r#"{"used":["/a.png","/new.png","/join"],"world":["/w.png"]}"#,
    );
    assert_eq!(plan["used"], serde_json::json!(["/new.png"]));
    cache.clear(Some(HOST));
    assert!(get(&cache, "/a.png").is_none());
    cache.flush();
    assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 0);
}

#[test]
fn a_damaged_file_goes_to_the_server() {
    let dir = Dir::new("damage");
    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    put(&cache, "/a.png", b"full");
    let origin = std::fs::read_dir(&dir.0)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let file = std::fs::read_dir(origin.join("files"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    std::fs::write(file, b"f").unwrap();
    assert!(get(&cache, "/a.png").is_none());
}

#[test]
fn an_upload_may_have_replaced_any_picture() {
    let dir = Dir::new("upload");
    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    put(&cache, "/tokens/me.webp", b"old");
    put(&cache, "/a.js", b"code");
    assert!(send(&cache, "POST", &format!("{HOST}/upload"), &[], b"").is_none());
    assert!(get(&cache, "/tokens/me.webp").is_none());
    assert!(get(&cache, "/a.js").is_some());
    let plan = command(&cache, "plan", r#"{"world":["/tokens/me.webp"]}"#);
    assert_eq!(plan["check"][0]["url"], "/tokens/me.webp");
    std::thread::sleep(std::time::Duration::from_millis(5));
    put(&cache, "/tokens/me.webp", b"new");
    assert_eq!(get(&cache, "/tokens/me.webp").unwrap(), b"new");
}

#[test]
fn remembers_the_world_and_its_cover() {
    let dir = Dir::new("world");
    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    put(&cache, "/worlds/w/cover.webp", b"picture");
    command(
        &cache,
        "world",
        r#"{"title":"Die Küste","cover":"/worlds/w/cover.webp"}"#,
    );
    // Stored as text/plain by `put`, so it is not a picture.
    assert_eq!(cache.stats()[0].last.title.as_deref(), Some("Die Küste"));
    assert!(!cache.stats()[0].last.has_cover);
    assert!(cache.stats()[0].worlds.is_empty());
}

#[test]
fn notices_whether_the_content_is_new() {
    let dir = Dir::new("same");
    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    let put = |bytes: &[u8]| {
        let meta = encode(&format!(
            r#"{{"id":"x","first":true,"done":{{"url":"/a.webp","size":{},"type":"image/webp"}}}}"#,
            bytes.len()
        ));
        let headers = [("x-flc-token", "secret"), ("x-flc-meta", &*meta)];
        let url = format!("{HOST}/__flc/put");
        let response = send(&cache, "POST", &url, &headers, bytes).unwrap();
        let answer: serde_json::Value = serde_json::from_slice(&read(response)).unwrap();
        answer["changed"].as_bool().unwrap()
    };
    let mut big = vec![7; 200_000];
    assert!(put(&big));
    assert!(!put(&big));
    big[199_999] = 8;
    assert!(put(&big));
    assert!(put(b"short"));
    assert_eq!(files(&dir.0), 1);
}

#[test]
fn keeps_the_worlds_of_a_server_apart() {
    let dir = Dir::new("worlds");
    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    put(&cache, "/a.js", b"code");
    command(&cache, "world", r#"{"id":"a","title":"Die Küste"}"#);
    command(&cache, "world", r#"{"id":"b","title":"Der Wald"}"#);
    command(&cache, "world", r#"{"id":"b","title":"Der Wald 2"}"#);
    cache.flush();

    let cache = Cache::open(&dir.0, "secret", 1 << 30);
    let stats = cache.stats().remove(0);
    assert_eq!(stats.last.title.as_deref(), Some("Der Wald 2"));
    assert_eq!(stats.worlds.len(), 2);
    assert_eq!(stats.worlds["a"].title.as_deref(), Some("Die Küste"));
    assert_eq!(stats.worlds["b"].title.as_deref(), Some("Der Wald 2"));
}
