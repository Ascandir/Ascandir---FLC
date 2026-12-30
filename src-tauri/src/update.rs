//! Brings the app to the newest release on GitHub. Nothing here runs unless the user asked for it,
//! except looking whether there is something new.
//!
//! The file is only used when it has the checksum GitHub states for it. On CachyOS and Arch a small
//! root helper (`packaging/install-update`) then checks it once more on its own and hands it to
//! pacman, on Windows the setup installs over the old version. Packages made otherwise lead to the
//! download page.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use ureq::tls::{RootCerts, TlsConfig};

use crate::{cache, paths};

const LATEST: &str =
    "https://api.github.com/repos/Ascandir/Ascandir---Foundry-Browser/releases/latest";
#[cfg(target_os = "windows")]
const FILE: &str = "Ascandir-FLC-Windows-Setup.exe";
#[cfg(not(target_os = "windows"))]
const FILE: &str = "Ascandir-FLC-CachyOS-x86_64.pkg.tar.zst";
/// Only part of the CachyOS package.
#[cfg(target_os = "linux")]
const HELPER: &str = "/usr/lib/ascandir-flc-update/install-update";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}

#[derive(Serialize)]
pub struct Update {
    version: String,
    notes: String,
    url: String,
    /// Size of the download. Missing when this copy of the app can't update itself.
    size: Option<u64>,
}

#[derive(Serialize, Clone)]
#[serde(tag = "step", rename_all = "lowercase")]
pub enum Progress {
    Loading { bytes: u64 },
    Installing,
}

#[tauri::command(async)]
pub fn update_check(app: AppHandle) -> Result<Option<Update>, String> {
    let release = latest(&agent())?;
    let Some(version) = newer(&app, &release)? else {
        return Ok(None);
    };
    let size = asset(&release)
        .filter(|_| can_install())
        .map(|asset| asset.size);
    Ok(Some(Update {
        version,
        notes: release.body.unwrap_or_default(),
        url: release.html_url,
        size,
    }))
}

/// Downloads and installs the newest version, then starts the app again. Answers `false` if the
/// user closed the password prompt.
#[tauri::command(async)]
pub fn update_install(app: AppHandle, progress: Channel<Progress>) -> Result<bool, String> {
    static RUNNING: Mutex<()> = Mutex::new(());
    let Ok(_running) = RUNNING.try_lock() else {
        return Err("Das Update läuft schon.".into());
    };

    let agent = agent();
    let release = latest(&agent)?;
    let version = newer(&app, &release)?.ok_or("Du hast schon die neueste Version.")?;
    let asset = asset(&release)
        .filter(|_| can_install())
        .ok_or("Für dieses System gibt es keine passende Datei.")?;

    let directory = directory(&app)?;
    let file = directory.join(FILE);
    let result = download(&agent, asset, &file, &progress).and_then(|()| {
        let _ = progress.send(Progress::Installing);
        install(&file, &version)
    });
    // On Windows the setup is running from there now. The next start removes it.
    if !(cfg!(target_os = "windows") && result.is_ok()) {
        let _ = fs::remove_dir_all(&directory);
    }
    if result? {
        restart(&app)?;
        return Ok(true);
    }
    Ok(false)
}

/// Removes what an update left behind.
pub fn clean_up(app: &AppHandle) {
    if let Ok(directory) = directory(app) {
        let _ = fs::remove_dir_all(directory);
    }
}

fn directory(app: &AppHandle) -> Result<PathBuf, String> {
    let beside = paths::files(app).map_err(|e| e.to_string())?;
    Ok(beside.with_file_name("update"))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn latest(agent: &ureq::Agent) -> Result<Release, String> {
    agent
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .map_err(|e| format!("GitHub ist nicht erreichbar ({e})."))
}

fn asset(release: &Release) -> Option<&Asset> {
    release.assets.iter().find(|asset| asset.name == FILE)
}

/// The version of the release, if it is newer than this app.
fn newer(app: &AppHandle, release: &Release) -> Result<Option<String>, String> {
    let current = &app.package_info().version;
    let current = [current.major, current.minor, current.patch];
    let version = release.tag_name.trim_start_matches('v');
    let numbers = numbers(version).ok_or("Die neueste Version hat eine unbekannte Nummer.")?;
    Ok((numbers > current).then(|| version.to_owned()))
}

/// Takes plain `1.2.3` only, as the version is passed on to other programs.
fn numbers(version: &str) -> Option<[u64; 3]> {
    if !version.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let numbers: Result<Vec<u64>, _> = version.split('.').map(str::parse).collect();
    numbers.ok()?.try_into().ok()
}

fn download(
    agent: &ureq::Agent,
    asset: &Asset,
    file: &Path,
    progress: &Channel<Progress>,
) -> Result<(), String> {
    let expected = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .ok_or("GitHub nennt keine Prüfsumme für die Datei.")?;
    if let Some(directory) = file.parent() {
        let _ = fs::remove_dir_all(directory);
        paths::protect(directory);
    }

    let failed = |e: &dyn std::fmt::Display| format!("Das Herunterladen ist gescheitert ({e}).");
    let mut response = agent
        .get(&asset.browser_download_url)
        .call()
        .map_err(|e| failed(&e))?;
    let mut body = response
        .body_mut()
        .with_config()
        .limit(asset.size + 1)
        .reader();
    let mut target = File::create(file).map_err(|e| failed(&e))?;
    let actual = copy(&mut body, &mut target, |bytes| {
        let _ = progress.send(Progress::Loading { bytes });
    })
    .map_err(|e| failed(&e))?;
    if !actual.eq_ignore_ascii_case(expected) {
        return Err("Die Datei ist beschädigt angekommen und wurde verworfen.".into());
    }
    Ok(())
}

/// Copies everything and returns its SHA-256. Reports about every megabyte.
fn copy(from: &mut impl Read, to: &mut impl Write, report: impl Fn(u64)) -> io::Result<String> {
    const STEP: u64 = 1 << 20;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let (mut bytes, mut reported) = (0, 0);
    loop {
        let read = from.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
        to.write_all(&buffer[..read])?;
        bytes += read as u64;
        if bytes - reported >= STEP {
            reported = bytes;
            report(bytes);
        }
    }
    to.flush()?;
    report(bytes);
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(target_os = "linux")]
fn can_install() -> bool {
    std::env::var_os("APPIMAGE").is_none() && Path::new(HELPER).exists()
}

#[cfg(target_os = "linux")]
fn install(file: &Path, version: &str) -> Result<bool, String> {
    let file = File::open(file).map_err(|e| e.to_string())?;
    let output = Command::new("pkexec")
        .args([HELPER, version])
        .stdin(file)
        .output()
        .map_err(|e| format!("Die Passwortabfrage konnte nicht starten ({e})."))?;
    match output.status.code() {
        Some(0) => Ok(true),
        // The prompt was closed.
        Some(126) => Ok(false),
        // From pkexec itself.
        Some(127) => Err(
            "Das Passwort wurde nicht angenommen, oder es läuft keine Passwortabfrage (Polkit)."
                .into(),
        ),
        _ => {
            let errors = String::from_utf8_lossy(&output.stderr);
            let reason = errors.lines().rev().find(|line| !line.trim().is_empty());
            Err(format!(
                "Die Installation ist gescheitert ({}).",
                reason.unwrap_or("ohne Begründung").trim()
            ))
        }
    }
}

/// Starts the new version once this one is gone, as Chromium allows only one at a time.
#[cfg(target_os = "linux")]
fn restart(app: &AppHandle) -> Result<(), String> {
    use std::os::unix::process::CommandExt;

    let program = tauri::process::current_binary(&app.env()).map_err(|e| e.to_string())?;
    Command::new("/bin/sh")
        .args([
            "-c",
            r#"n=0; while kill -0 "$1" 2>/dev/null && [ $n -lt 150 ]; do sleep 0.2; n=$((n+1)); done; exec "$2""#,
            "sh",
            &std::process::id().to_string(),
        ])
        .arg(program)
        .process_group(0)
        .spawn()
        .map_err(|e| format!("Das Update ist installiert. Bitte starte die App neu ({e})."))?;
    quit(app);
    Ok(())
}

#[cfg(target_os = "windows")]
fn can_install() -> bool {
    true
}

/// Only starts the setup: it can't replace the program before that has ended.
#[cfg(target_os = "windows")]
fn install(file: &Path, _version: &str) -> Result<bool, String> {
    use std::os::windows::process::CommandExt;

    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let directory = program.parent().ok_or("unknown install directory")?;
    Command::new(file)
        // Without questions, and with the app started again in the end.
        .args(["/P", "/R", "/UPDATE"])
        // Has to come last, and without quotes.
        .raw_arg(format!("/D={}", directory.display()))
        .spawn()
        .map_err(|e| format!("Das Setup konnte nicht starten ({e})."))?;
    Ok(true)
}

#[cfg(target_os = "windows")]
fn restart(app: &AppHandle) -> Result<(), String> {
    quit(app);
    Ok(())
}

#[cfg(target_os = "macos")]
fn can_install() -> bool {
    false
}

#[cfg(target_os = "macos")]
fn install(_file: &Path, _version: &str) -> Result<bool, String> {
    Ok(false)
}

#[cfg(target_os = "macos")]
fn restart(_app: &AppHandle) -> Result<(), String> {
    Ok(())
}

/// Ends the app even if a page doesn't want to close.
#[cfg(not(target_os = "macos"))]
fn quit(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        handle.state::<cache::FileCache>().flush();
        std::process::exit(0);
    });
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(numbers("0.10.0") > numbers("0.9.9"));
        assert_eq!(numbers("1.2.3"), Some([1, 2, 3]));
        for bad in [
            "1.2", "1.2.3.4", "1.2.3-rc", "", "1..2", "1.2.+3", "1.2.3; x",
        ] {
            assert_eq!(numbers(bad), None, "{bad}");
        }
    }

    #[test]
    fn copies_and_hashes() {
        let mut target = Vec::new();
        let hash = copy(&mut &b"abc"[..], &mut target, |_| {}).unwrap();
        assert_eq!(target, b"abc");
        assert!(hash.starts_with("ba7816bf8f01cfea"));
    }
}
