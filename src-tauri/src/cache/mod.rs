//! Connects the file cache (`cache-core`) to the browser engine and to the FLC window.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

use flc_cache::{Cache, OriginStats};
use serde::Deserialize;
use tauri::{AppHandle, State, Url};
use tauri_plugin_opener::OpenerExt;

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod cef;
#[cfg(target_os = "windows")]
mod webview2;

const GIB: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheOptions {
    enabled: bool,
    /// Also load files of the world that were not needed yet.
    world: bool,
    max_gib: u64,
}

/// `host:port` of the servers opened so far.
#[derive(Clone, Default)]
pub struct Hosts(Arc<Mutex<HashSet<String>>>);

impl Hosts {
    fn insert(&self, host: String) {
        self.0.lock().unwrap().insert(host);
    }

    fn contains(&self, url: &str) -> bool {
        url.split_once("://")
            .and_then(|(_, rest)| rest.split(['/', '?', '#']).next())
            .is_some_and(|host| self.0.lock().unwrap().contains(host))
    }
}

pub struct FileCache {
    directory: PathBuf,
    cache: Arc<Cache>,
    hosts: Hosts,
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    registered: Once,
}

impl FileCache {
    pub fn new(directory: PathBuf) -> Self {
        let token = format!(
            "{:016x}{:016x}",
            rand::random::<u64>(),
            rand::random::<u64>()
        );
        let cache = Arc::new(Cache::open(&directory, token, 20 * GIB));
        let saved = cache.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(5));
                saved.flush();
            }
        });
        Self {
            directory,
            cache,
            hosts: Hosts::default(),
            registered: Once::new(),
        }
    }

    pub fn flush(&self) {
        self.cache.flush();
    }

    /// Prepares the cache for a server window. Returns the script the window has to run.
    pub fn prepare(&self, _app: &AppHandle, url: &Url, options: CacheOptions) -> Option<String> {
        self.cache.set_enabled(options.enabled);
        if !options.enabled {
            return None;
        }
        self.cache.set_max_bytes(options.max_gib.max(1) * GIB);
        // The modules may have been updated since this server was opened the last time.
        self.cache.expire_code(&url.origin().ascii_serialization());

        let host = match url.port() {
            Some(port) => format!("{}:{port}", url.host_str()?),
            None => url.host_str()?.to_string(),
        };
        self.hosts.insert(host.clone());
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        self.registered
            .call_once(|| cef::register(_app, &self.cache, &self.hosts));

        let config = serde_json::json!({
            "token": self.cache.token(),
            "hosts": [host],
            "world": options.world,
        });
        Some(include_str!("page.js").replacen("= __FLC__;", &format!("= {config};"), 1))
    }

    /// WebView2 has no place shared by all windows, so every window is connected on its own.
    #[cfg(target_os = "windows")]
    pub fn connect(&self, window: &tauri::WebviewWindow) -> tauri::Result<()> {
        webview2::connect(window, &self.cache, &self.hosts)
    }
}

#[tauri::command]
pub fn cache_stats(cache: State<'_, FileCache>) -> Vec<OriginStats> {
    cache.cache.stats()
}

/// The cover picture of a server's world, as raw bytes.
#[tauri::command(async)]
pub fn cache_cover(cache: State<'_, FileCache>, origin: String) -> tauri::ipc::Response {
    tauri::ipc::Response::new(cache.cache.cover(&origin).unwrap_or_default())
}

#[tauri::command(async)]
pub fn cache_open_folder(app: AppHandle, cache: State<'_, FileCache>) -> Result<(), String> {
    std::fs::create_dir_all(&cache.directory).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(cache.directory.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn cache_clear(cache: State<'_, FileCache>, origin: Option<String>) {
    cache.cache.clear(origin.as_deref());
}
