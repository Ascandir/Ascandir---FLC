mod cache;
mod downloads;
mod paths;
mod status;
mod update;
#[cfg(target_os = "linux")]
mod x11_bridge;

use tauri::webview::{NewWindowResponse, WebviewWindowBuilder};
use tauri::{AppHandle, LogicalSize, Manager};

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("Failed to read file: {e}"))
}

#[tauri::command]
fn write_text_file(path: String, contents: String) -> Result<(), String> {
    std::fs::write(&path, contents).map_err(|e| format!("Failed to write file: {e}"))
}

#[tauri::command]
async fn open_webview(
    app: AppHandle,
    source: tauri::Window,
    url: String,
    id: String,
    title: String,
    incognito: bool,
    device_pixel_ratio: f64,
    cache_options: cache::CacheOptions,
) -> Result<(), String> {
    // Sanitize ID to remove non-alphanumeric characters
    let sanitized_id: String = id.chars().filter(|c| c.is_alphanumeric()).collect();
    let mut new_id = format!("foundry{}", sanitized_id);

    // Check if a window with this label already exists
    if app.webview_windows().contains_key(&new_id) {
        let random_number = rand::random::<u32>() % 1000000;
        new_id = format!("foundry{}{}", sanitized_id, random_number);
    }

    // Open on the display the Join button was clicked from instead of always on the primary one.
    let target_monitor = source
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    let target_position = target_monitor.as_ref().map(|monitor| {
        let scale = monitor.scale_factor().max(1.0);
        let position = monitor.position();
        let size = monitor.size();
        (
            (position.x as f64 + size.width as f64 / 2.0) / scale,
            (position.y as f64 + size.height as f64 / 2.0) / scale,
        )
    });

    let url: tauri::Url = url.parse().map_err(|e| format!("Invalid URL: {}", e))?;

    let cache_script = if incognito {
        None
    } else {
        app.state::<cache::FileCache>().prepare(&url, cache_options)
    };

    let builder = WebviewWindowBuilder::new(&app, &new_id, tauri::WebviewUrl::External(url))
        .title(format!("Foundry VTT - {}", title))
        .center()
        .closable(true)
        .devtools(true)
        .disable_drag_drop_handler()
        .focused(true)
        .general_autofill_enabled(false)
        .incognito(incognito)
        .maximizable(true)
        .minimizable(true)
        .resizable(true)
        .zoom_hotkeys_enabled(true)
        .on_new_window(|_url, _features| {
            // Allow popup windows to open
            NewWindowResponse::Allow
        });

    // On Linux, CEF scales pages by the X11 font DPI on top of the GTK scale that window sizes use,
    // so 1280x800 can leave Foundry less than its 1024x768 minimum. The FLC window runs in the same
    // CEF, so its device pixel ratio tells how much bigger the window has to be. The margin leaves
    // room for the title bar and panels missing from the reported work area.
    let builder = if cfg!(target_os = "linux") {
        let window_scale = source.scale_factor().unwrap_or(1.0);
        let page_scale = (device_pixel_ratio / window_scale).max(1.0);
        builder
            .inner_size(1280.0 * page_scale, 800.0 * page_scale)
            .prevent_overflow_with_margin(LogicalSize::new(0.0, 80.0))
    } else {
        builder.inner_size(1280.0, 800.0)
    };

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let builder = builder.on_download(downloads::accept);

    let cached = cache_script.is_some();
    let builder = match cache_script {
        Some(script) => builder.initialization_script(script),
        None => builder,
    };

    // Supplying a position inside the source window's monitor makes `center()` pick that
    // monitor, since the runtime chooses the monitor containing the requested position.
    let builder = if let Some((x, y)) = target_position {
        builder.position(x, y)
    } else {
        builder
    };

    #[cfg(target_os = "linux")]
    let builder = builder
        .initialization_script_for_all_frames(include_str!("linux-select-dropdown.js"))
        .initialization_script(include_str!("linux-drag-drop.js"));

    #[cfg(target_os = "windows")]
    let builder = builder
        .initialization_script_for_all_frames(include_str!("windows-disable-spellcheck.js"))
        .data_directory(webview_data(&app).map_err(|e| e.to_string())?);

    let window = builder
        .build()
        .map_err(|e| format!("Failed to create webview: {}", e))?;

    // On Windows, a logical position can fall inside several monitors when their scales differ, so
    // the window may open on the wrong one. Physical positions are unambiguous.
    if cfg!(target_os = "windows")
        && let Some(target) = target_monitor
        && let Ok(Some(current)) = window.current_monitor()
        && current.position() != target.position()
    {
        let _ = window.set_position(*target.position());
        let _ = window.center();
    }

    if cached {
        app.state::<cache::FileCache>()
            .connect(&window)
            .map_err(|e| format!("Failed to connect the cache: {}", e))?;
    }
    #[cfg(target_os = "linux")]
    let _ = app.run_on_main_thread(move || x11_bridge::connect(&window));

    #[cfg(target_os = "windows")]
    downloads::ask_where_to_save(&window)
        .map_err(|e| format!("Failed to set up downloads: {}", e))?;

    Ok(())
}

/// The folder for the settings files, see [`paths::data`].
#[tauri::command]
fn data_directory(app: AppHandle) -> Result<std::path::PathBuf, String> {
    paths::data(&app).map_err(|e| e.to_string())
}

/// Moves (8) or resizes (0 to 7, clockwise from the top left) the window along with the mouse.
#[cfg(target_os = "linux")]
#[tauri::command]
fn move_or_resize(window: tauri::WebviewWindow, direction: u8) -> Result<(), String> {
    if direction > 8 {
        return Err("unknown direction".into());
    }
    let moved = window.clone();
    window
        .run_on_main_thread(move || x11_bridge::move_or_resize(&moved, direction.into()))
        .map_err(|e| e.to_string())
}

/// Rounds the corners of the window, `radius` in pixels of the screen. Maximized it stays square.
#[tauri::command]
fn round_corners(window: tauri::WebviewWindow, radius: u16) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let rounded = window.clone();
        window
            .run_on_main_thread(move || x11_bridge::round(&rounded, radius.min(200).into()))
            .map_err(|e| e.to_string())?;
    }
    // Windows 11 has a radius of its own. Older versions refuse, and stay square.
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Graphics::Dwm::{
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
        };
        let _ = radius;
        let round = DWMWCP_ROUND;
        let handle = window.hwnd().map_err(|e| e.to_string())?;
        // SAFETY: the window is alive, and the size belongs to the value.
        let _ = unsafe {
            DwmSetWindowAttribute(
                handle,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const round).cast(),
                size_of_val(&round) as u32,
            )
        };
    }
    #[cfg(target_os = "macos")]
    let _ = (window, radius);
    Ok(())
}

/// The server to open right away: `--join <name or URL>`, for shortcuts to a campaign.
#[tauri::command]
fn startup_server() -> Option<String> {
    std::env::args().skip_while(|arg| arg != "--join").nth(1)
}

/// Cookies and the browser's own cache.
#[cfg(target_os = "windows")]
fn webview_data(app: &AppHandle) -> tauri::Result<std::path::PathBuf> {
    Ok(paths::data(app)?.join("webview"))
}

fn open_main_window(app: &AppHandle) -> tauri::Result<()> {
    let config = &app.config().app.windows[0];
    let builder = WebviewWindowBuilder::from_config(app, config)?;
    #[cfg(target_os = "windows")]
    let builder = builder.data_directory(webview_data(app)?);
    let window = builder.build()?;
    #[cfg(target_os = "linux")]
    x11_bridge::connect(&window);
    let _ = window;
    Ok(())
}

/// Windows: the system WebView2, through wry.
#[cfg(target_os = "windows")]
fn webview_runtime() -> tauri_runtime_wry::Wry {
    tauri_runtime_wry::Wry::default()
}

/// macOS and Linux: Chromium, through CEF, shipped with the app.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn webview_runtime() -> tauri_runtime_cef::Cef {
    tauri_runtime_cef::Cef::default()
        .spell_checking(false)
        // Without the `--`, switches are passed as plain arguments, which Chromium ignores.
        .command_line_args([
            // The same switch Windows passes to WebView2 in `run`. Unlike the original FLC, nothing
            // here relaxes how invalid certificates or http content in https pages are treated.
            ("--force-high-performance-gpu", None::<&str>),
            // Keep out the extensions installed system-wide for Chrome and Chromium.
            ("--disable-extensions", None),
            // Chromium's own cache still serves what the file cache leaves out.
            ("--disk-cache-size", Some("2000000000")),
        ])
}

#[cfg(not(mobile))]
pub fn run() {
    #[cfg(target_os = "windows")]
    unsafe {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--force-high-performance-gpu --block-new-web-contents=false",
        );
    }

    // CEF always runs as an X11 window (XWayland under Wayland):
    // - Clear `EGL_PLATFORM` so an inherited `EGL_PLATFORM=wayland` doesn't clash with X11 EGL.
    // - Under Wayland, some desktops export `GDK_SCALE=2` regardless of the monitor (Omarchy's
    //   default), which renders XWayland apps at double size on a 1x display, so default to 1x
    //   there while leaving pure X11 HiDPI setups alone. `FLC_GDK_SCALE` overrides either.
    #[cfg(target_os = "linux")]
    unsafe {
        std::env::remove_var("EGL_PLATFORM");

        if let Ok(scale) = std::env::var("FLC_GDK_SCALE") {
            std::env::set_var("GDK_SCALE", scale);
        } else if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) {
            std::env::set_var("GDK_SCALE", "1");
        }
    }

    #[cfg(target_os = "linux")]
    {
        x11_bridge::name_program();
        x11_bridge::wait_for_server(true);
    }

    tauri::Builder::default()
        .runtime(webview_runtime())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let app = app.handle();
            if let Err(error) = paths::adopt_original_data(app) {
                eprintln!("Failed to copy the server list from the original FLC: {error}");
            }
            for directory in [paths::data(app)?, paths::files(app)?] {
                paths::protect(&directory);
            }
            update::clean_up(app);
            app.manage(cache::FileCache::new(paths::files(app)?));
            open_main_window(app)?;
            #[cfg(target_os = "linux")]
            x11_bridge::wait_for_server(false);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_webview,
            read_text_file,
            write_text_file,
            data_directory,
            startup_server,
            status::server_status,
            update::update_check,
            update::update_install,
            #[cfg(target_os = "linux")]
            move_or_resize,
            round_corners,
            cache::cache_stats,
            cache::cache_cover,
            cache::cache_open_folder,
            cache::cache_clear
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<cache::FileCache>().flush();
            }
        });
}
