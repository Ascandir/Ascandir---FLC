use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

/// How long checked code stays usable when no login page is visited in between.
const CODE_LEASE_MS: u64 = 12 * 60 * 60 * 1000;
const INDEX: &str = "index.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Code,
    Media,
}

/// Decides by file extension whether a URL can be cached. Pages and API routes have none.
pub fn kind_of(url: &Url) -> Option<Kind> {
    let path = url.path().to_ascii_lowercase();
    if path.contains("/socket.io/") || path.contains("/cdn-cgi/") || path.contains("/api/") {
        return None;
    }
    let (_, extension) = path.rsplit('/').next()?.rsplit_once('.')?;
    match extension {
        "js" | "mjs" | "css" | "json" | "html" | "htm" | "hbs" | "handlebars" | "wasm" | "map"
        | "txt" | "md" | "csv" | "xml" | "yml" | "yaml" => Some(Kind::Code),
        "webp" | "png" | "jpg" | "jpeg" | "gif" | "svg" | "avif" | "bmp" | "tiff" | "ico"
        | "apng" | "mp3" | "ogg" | "oga" | "opus" | "wav" | "flac" | "m4a" | "aac" | "mid"
        | "mp4" | "webm" | "m4v" | "ogv" | "woff" | "woff2" | "ttf" | "otf" | "eot" | "pdf"
        | "glb" | "gltf" | "ktx2" | "basis" | "bin" | "fbx" | "obj" | "mtl" | "stl" => {
            Some(Kind::Media)
        }
        _ => None,
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub file: String,
    pub size: u64,
    pub content_type: String,
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub last_modified: Option<String>,
    /// When the file was last known to match the server.
    pub verified_at: u64,
    pub used_at: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    origin: String,
    /// Name and cover picture of the world seen last.
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    cover: Option<String>,
    /// All worlds seen so far, by the name the server's status uses for them.
    #[serde(default)]
    worlds: BTreeMap<String, World>,
    /// The last upload from this computer. It may have replaced any file, so stored media has to be
    /// compared with the server again before its use.
    #[serde(default)]
    uploaded_at: u64,
    entries: HashMap<String, Entry>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct World {
    pub title: Option<String>,
    pub cover: Option<String>,
}

impl Index {
    /// The picture stored as `cover`, if it has a sane size and a format without scripts.
    fn cover_entry(&self, cover: Option<&String>) -> Option<&Entry> {
        let entry = self.entries.get(cover?)?;
        let picture = [
            "image/webp",
            "image/png",
            "image/jpeg",
            "image/avif",
            "image/gif",
        ]
        .iter()
        .any(|kind| entry.content_type.starts_with(kind));
        (picture && entry.size < 40 * 1024 * 1024).then_some(entry)
    }

    fn world_stats(&self, title: &Option<String>, cover: &Option<String>) -> WorldStats {
        WorldStats {
            title: title.clone(),
            has_cover: self.cover_entry(cover.as_ref()).is_some(),
        }
    }
}

struct Origin {
    dir: PathBuf,
    index: Index,
    dirty: bool,
    /// Code checked before this moment is not trusted anymore.
    lease_start: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct WorldStats {
    pub title: Option<String>,
    /// Whether [`Cache::cover`] has a picture.
    pub has_cover: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct OriginStats {
    pub origin: String,
    /// The world seen last.
    #[serde(flatten)]
    pub last: WorldStats,
    pub worlds: BTreeMap<String, WorldStats>,
    pub files: usize,
    pub bytes: u64,
}

#[derive(Default)]
struct State {
    origins: HashMap<String, Origin>,
}

pub struct Cache {
    root: PathBuf,
    state: Mutex<State>,
    enabled: AtomicBool,
    max_bytes: AtomicU64,
    counter: AtomicU64,
    pub(crate) token: String,
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(crate) fn origin_of(url: &Url) -> String {
    url.origin().ascii_serialization()
}

/// The part of a URL below its origin, which is what the index is keyed by.
pub(crate) fn key_of(url: &Url) -> String {
    url[url::Position::BeforePath..url::Position::AfterQuery].to_string()
}

impl Cache {
    /// `token` authorizes changes to the cache, see [`crate::TOKEN_HEADER`].
    pub fn open(root: impl Into<PathBuf>, token: impl Into<String>, max_bytes: u64) -> Self {
        let root = root.into();
        let mut state = State::default();
        for dir in fs::read_dir(&root).into_iter().flatten().flatten() {
            let dir = dir.path();
            // Uploads that were cut off by closing the app.
            let _ = fs::remove_dir_all(dir.join("tmp"));
            let index = fs::read(dir.join(INDEX))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Index>(&bytes).ok());
            if let Some(index) = index {
                let origin = index.origin.clone();
                let lease_start = now();
                state.origins.insert(
                    origin,
                    Origin {
                        dir,
                        index,
                        dirty: false,
                        lease_start,
                    },
                );
            } else if dir.is_dir() && dir.join("files").is_dir() {
                // Without a readable index the files are of no use and would never be deleted.
                let _ = fs::remove_dir_all(dir);
            }
        }
        Self {
            root,
            state: Mutex::new(state),
            enabled: AtomicBool::new(true),
            max_bytes: AtomicU64::new(max_bytes),
            counter: AtomicU64::new(0),
            token: token.into(),
        }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_max_bytes(&self, max_bytes: u64) {
        self.max_bytes.store(max_bytes, Ordering::Relaxed);
        self.evict(&mut self.lock());
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn origin<'a>(&self, state: &'a mut State, origin: &str) -> &'a mut Origin {
        state
            .origins
            .entry(origin.to_string())
            .or_insert_with(|| Origin {
                dir: self.root.join(hash(origin)),
                index: Index {
                    origin: origin.to_string(),
                    ..Index::default()
                },
                dirty: false,
                lease_start: 0,
            })
    }

    /// Requires code to be compared with the server again before it is used.
    pub fn expire_code(&self, origin: &str) {
        if let Some(origin) = self.lock().origins.get_mut(origin) {
            origin.lease_start = now() + 1;
        }
    }

    /// Has media compared with the server again, see `Index::uploaded_at`.
    pub(crate) fn expire_media(&self, origin: &str) {
        if let Some(origin) = self.lock().origins.get_mut(origin) {
            origin.index.uploaded_at = now() + 1;
            origin.dirty = true;
        }
    }

    /// Remembers what a world looks like. `id` is missing if the server doesn't say which one runs.
    pub(crate) fn describe(&self, origin: &str, id: Option<String>, world: World) {
        const MOST: usize = 200;
        if let Some(origin) = self.lock().origins.get_mut(origin) {
            let worlds = &mut origin.index.worlds;
            if let Some(id) = id
                && (worlds.len() < MOST || worlds.contains_key(&id))
            {
                worlds.insert(id, world.clone());
            }
            origin.index.title = world.title;
            origin.index.cover = world.cover;
            origin.dirty = true;
        }
    }

    /// The cover picture of a world on `origin`, or of the one seen last.
    pub fn cover(&self, origin: &str, world: Option<&str>) -> Option<Vec<u8>> {
        let path = {
            let state = self.lock();
            let origin = state.origins.get(origin)?;
            let index = &origin.index;
            let cover = match world {
                Some(world) => index.worlds.get(world)?.cover.as_ref(),
                None => index.cover.as_ref(),
            };
            let entry = index.cover_entry(cover)?;
            origin.dir.join("files").join(&entry.file)
        };
        fs::read(path).ok()
    }

    /// Opens the stored file for `url` if it may be used right now.
    pub(crate) fn lookup(&self, url: &Url) -> Option<(Entry, File)> {
        let kind = kind_of(url)?;
        let key = key_of(url);
        let mut state = self.lock();
        let origin = state.origins.get_mut(&origin_of(url))?;
        let uploaded_at = origin.index.uploaded_at;
        let entry = origin.index.entries.get_mut(&key)?;
        let now = now();
        if kind == Kind::Media && entry.verified_at < uploaded_at {
            return None;
        }
        if kind == Kind::Code
            && (entry.verified_at < origin.lease_start
                || now.saturating_sub(entry.verified_at) > CODE_LEASE_MS)
        {
            return None;
        }
        let file = File::open(origin.dir.join("files").join(&entry.file))
            .ok()
            .filter(|file| file.metadata().is_ok_and(|meta| meta.len() == entry.size));
        origin.dirty = true;
        match file {
            Some(file) => {
                entry.used_at = now;
                Some((entry.clone(), file))
            }
            None => {
                // Deleted or damaged from outside.
                origin.index.entries.remove(&key);
                None
            }
        }
    }

    /// Entries of `origin`, most recently used first.
    pub(crate) fn entries(&self, origin: &str, kind: Kind) -> Vec<(String, Entry)> {
        let state = self.lock();
        let Some(data) = state.origins.get(origin) else {
            return Vec::new();
        };
        let mut entries: Vec<_> = data
            .index
            .entries
            .iter()
            .filter(|(key, _)| {
                Url::parse(&format!("{origin}{key}")).is_ok_and(|url| kind_of(&url) == Some(kind))
            })
            .map(|(key, entry)| (key.clone(), entry.clone()))
            .collect();
        entries.sort_by_key(|(_, entry)| std::cmp::Reverse(entry.used_at));
        entries
    }

    /// The entry for a URL, and whether it still needs a comparison with the server.
    pub(crate) fn peek(&self, url: &Url, max_age_ms: u64) -> Option<(Entry, bool)> {
        let mut state = self.lock();
        let origin = state.origins.get_mut(&origin_of(url))?;
        let now = now();
        let lease_start = origin.lease_start;
        let uploaded_at = origin.index.uploaded_at;
        let entry = origin.index.entries.get_mut(&key_of(url))?;
        // The page asks about files it uses or that belong to the world, so keep them around.
        entry.used_at = now;
        origin.dirty = true;
        let stale = match kind_of(url)? {
            Kind::Code => {
                entry.verified_at < lease_start
                    || now.saturating_sub(entry.verified_at) > CODE_LEASE_MS / 2
            }
            Kind::Media => {
                entry.verified_at < uploaded_at
                    || now.saturating_sub(entry.verified_at) > max_age_ms
            }
        };
        Some((entry.clone(), stale))
    }

    pub(crate) fn mark_verified(&self, origin: &str, keys: &[String], at: u64) {
        let mut state = self.lock();
        let Some(origin) = state.origins.get_mut(origin) else {
            return;
        };
        for key in keys {
            if let Some(entry) = origin.index.entries.get_mut(key) {
                entry.verified_at = at;
                origin.dirty = true;
            }
        }
    }

    pub(crate) fn remove(&self, origin: &str, keys: &[String]) {
        let mut state = self.lock();
        let Some(origin) = state.origins.get_mut(origin) else {
            return;
        };
        for key in keys {
            if let Some(entry) = origin.index.entries.remove(key) {
                let _ = fs::remove_file(origin.dir.join("files").join(entry.file));
                origin.dirty = true;
            }
        }
    }

    /// Appends to an unfinished upload. `id` must be alphanumeric.
    pub(crate) fn append(
        &self,
        origin: &str,
        id: &str,
        first: bool,
        bytes: &[u8],
    ) -> std::io::Result<()> {
        let path = self.upload_path(origin, id);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut options = File::options();
        if first {
            options.write(true).create(true).truncate(true);
        } else {
            options.append(true);
        }
        options.open(path)?.write_all(bytes)
    }

    fn upload_path(&self, origin: &str, id: &str) -> PathBuf {
        self.root.join(hash(origin)).join("tmp").join(id)
    }

    pub(crate) fn abort(&self, origin: &str, id: &str) {
        let _ = fs::remove_file(self.upload_path(origin, id));
    }

    /// Turns a finished upload into the stored file for `url`. Returns whether its content is new.
    pub(crate) fn commit(&self, url: &Url, id: &str, mut entry: Entry) -> std::io::Result<bool> {
        let origin_name = origin_of(url);
        let key = key_of(url);
        let upload = self.upload_path(&origin_name, id);
        if fs::metadata(&upload)?.len() != entry.size {
            let _ = fs::remove_file(&upload);
            return Err(std::io::Error::other("incomplete upload"));
        }

        // Servers may send a file again that is the same, just with another date.
        let known = {
            let state = self.lock();
            state.origins.get(&origin_name).and_then(|origin| {
                let old = origin.index.entries.get(&key)?;
                (old.size == entry.size).then(|| origin.dir.join("files").join(&old.file))
            })
        };
        let changed = !known.is_some_and(|known| same_content(&known, &upload).unwrap_or(false));

        // A new name for every version, so a file that is being read is never replaced.
        entry.file = format!(
            "{}-{:x}{:x}",
            hash(&key),
            now(),
            self.counter.fetch_add(1, Ordering::Relaxed)
        );
        entry.used_at = now();

        let mut state = self.lock();
        let origin = self.origin(&mut state, &origin_name);
        let files = origin.dir.join("files");
        fs::create_dir_all(&files)?;
        fs::rename(&upload, files.join(&entry.file))?;
        origin.dirty = true;
        if let Some(old) = origin.index.entries.insert(key, entry) {
            let _ = fs::remove_file(files.join(old.file));
        }
        self.evict(&mut state);
        Ok(changed)
    }

    /// Drops the files that were not used for the longest time once the limit is exceeded.
    fn evict(&self, state: &mut State) {
        let max = self.max_bytes.load(Ordering::Relaxed);
        let mut total: u64 = state
            .origins
            .values()
            .flat_map(|origin| origin.index.entries.values())
            .map(|entry| entry.size)
            .sum();
        if total <= max {
            return;
        }
        let mut oldest: Vec<_> = state
            .origins
            .iter()
            .flat_map(|(name, origin)| {
                origin
                    .index
                    .entries
                    .iter()
                    .map(|(key, entry)| (entry.used_at, name.clone(), key.clone()))
            })
            .collect();
        oldest.sort();
        for (_, name, key) in oldest {
            // Some headroom, so not every new file triggers this again.
            if total <= max / 10 * 9 {
                break;
            }
            let Some(origin) = state.origins.get_mut(&name) else {
                continue;
            };
            if let Some(entry) = origin.index.entries.remove(&key) {
                let _ = fs::remove_file(origin.dir.join("files").join(&entry.file));
                total -= entry.size;
                origin.dirty = true;
            }
        }
    }

    /// Whether another file of `size` bytes can be stored without dropping files used recently.
    pub(crate) fn has_room(&self) -> bool {
        let max = self.max_bytes.load(Ordering::Relaxed);
        self.stats().iter().map(|origin| origin.bytes).sum::<u64>() < max / 10 * 9
    }

    pub fn stats(&self) -> Vec<OriginStats> {
        let mut stats: Vec<_> = self
            .lock()
            .origins
            .values()
            .filter(|origin| !origin.index.entries.is_empty())
            .map(|origin| OriginStats {
                origin: origin.index.origin.clone(),
                last: origin
                    .index
                    .world_stats(&origin.index.title, &origin.index.cover),
                worlds: origin
                    .index
                    .worlds
                    .iter()
                    .map(|(id, world)| {
                        let stats = origin.index.world_stats(&world.title, &world.cover);
                        (id.clone(), stats)
                    })
                    .collect(),
                files: origin.index.entries.len(),
                bytes: origin.index.entries.values().map(|entry| entry.size).sum(),
            })
            .collect();
        stats.sort_by(|a, b| a.origin.cmp(&b.origin));
        stats
    }

    /// Deletes everything stored for one server, or for all of them.
    pub fn clear(&self, only: Option<&str>) {
        let mut state = self.lock();
        state.origins.retain(|name, origin| {
            if only.is_some_and(|only| only != name) {
                return true;
            }
            let _ = fs::remove_dir_all(&origin.dir);
            false
        });
    }

    /// Writes changed indexes to disk. Call regularly and before exiting.
    pub fn flush(&self) {
        let pending: Vec<_> = {
            let mut state = self.lock();
            state
                .origins
                .values_mut()
                .filter_map(|origin| {
                    if !std::mem::take(&mut origin.dirty) {
                        return None;
                    }
                    let json = serde_json::to_vec(&origin.index).ok()?;
                    Some((origin.dir.clone(), json))
                })
                .collect()
        };
        for (dir, json) in pending {
            if let Err(error) = write_atomically(&dir, &json) {
                eprintln!(
                    "Failed to save the cache index in {}: {error}",
                    dir.display()
                );
            }
        }
    }
}

fn same_content(a: &Path, b: &Path) -> std::io::Result<bool> {
    let mut a = BufReader::with_capacity(1 << 16, File::open(a)?);
    let mut b = BufReader::with_capacity(1 << 16, File::open(b)?);
    loop {
        let (left, right) = (a.fill_buf()?, b.fill_buf()?);
        let length = left.len().min(right.len());
        if length == 0 {
            return Ok(left.len() == right.len());
        }
        if left[..length] != right[..length] {
            return Ok(false);
        }
        a.consume(length);
        b.consume(length);
    }
}

fn write_atomically(dir: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // Gone after `clear`; don't bring it back.
    if !dir.is_dir() {
        return Ok(());
    }
    let temporary = dir.join("index.json.new");
    fs::write(&temporary, bytes)?;
    fs::rename(temporary, dir.join(INDEX))
}
