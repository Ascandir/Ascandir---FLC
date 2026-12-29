//! Where the app keeps its data.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

/// Windows: everything stays in the installation folder the user picked, so nothing piles up on
/// drive C. Elsewhere, and when that folder is read-only, the usual place for app data.
pub fn data(app: &AppHandle) -> tauri::Result<PathBuf> {
    #[cfg(target_os = "windows")]
    if let Some(directory) = beside_the_app() {
        return Ok(directory);
    }
    app.path().app_data_dir()
}

/// Files that can be deleted without losing anything.
pub fn files(app: &AppHandle) -> tauri::Result<PathBuf> {
    #[cfg(target_os = "windows")]
    let directory = data(app)?;
    #[cfg(not(target_os = "windows"))]
    let directory = app.path().app_cache_dir()?;
    Ok(directory.join("foundry-files"))
}

#[cfg(target_os = "windows")]
fn beside_the_app() -> Option<PathBuf> {
    let directory = std::env::current_exe().ok()?.parent()?.join("data");
    std::fs::create_dir_all(&directory).ok()?;
    let probe = directory.join(".write-test");
    std::fs::write(&probe, b"").ok()?;
    let _ = std::fs::remove_file(probe);
    Some(directory)
}

/// Keeps other users of the computer out: server passwords and logins are in there.
pub fn protect(directory: &std::path::Path) {
    let _ = std::fs::create_dir_all(directory);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700));
    }
}

/// Takes over the server list and settings of the original FLC on the first start.
pub fn adopt_original_data(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let own = data(app)?;
    let original = app
        .path()
        .app_data_dir()?
        .with_file_name("com.phenomen.flc");
    if own.join("servers.json").exists() || !original.join("servers.json").exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&own)?;
    for file in ["settings.json", "nodeservers.json", "servers.json"] {
        if original.join(file).exists() && !own.join(file).exists() {
            std::fs::copy(original.join(file), own.join(file))?;
        }
    }
    Ok(())
}
