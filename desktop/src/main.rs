//! Desktop window around the GazFlow server and its web interface.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use anyhow::{Context, Result};
use serde::Serialize;
use tauri::{
    AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder,
    ipc::{InvokeBody, Request},
    webview::NewWindowResponse,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

mod engine;
mod settings;

use engine::{Engine, Launch};
use settings::Settings;

struct Paths {
    resources: PathBuf,
    data: PathBuf,
    settings: PathBuf,
    log: PathBuf,
}

struct Desktop {
    paths: Paths,
    settings: Mutex<Settings>,
    engine: Mutex<Option<Engine>>,
    /// Incremented before each intended stop, to recognize an unexpected one.
    generation: AtomicU64,
}

#[derive(Serialize)]
struct SettingsView {
    available: usize,
    default_threads: usize,
    max_threads: Option<usize>,
    data_dir: PathBuf,
    version: String,
}

type Reply<T> = std::result::Result<T, String>;

fn explain(error: impl Into<anyhow::Error>) -> String {
    format!("{:#}", error.into())
}

#[tauri::command]
fn desktop_settings(app: AppHandle) -> SettingsView {
    let desktop = app.state::<Desktop>();
    let available = settings::available_threads();
    SettingsView {
        available,
        default_threads: settings::default_threads(available),
        max_threads: desktop
            .settings
            .lock()
            .unwrap()
            .effective_maximum(available),
        data_dir: desktop.paths.data.clone(),
        version: app.package_info().version.to_string(),
    }
}

#[tauri::command(async)]
fn set_max_threads(app: AppHandle, maximum: Option<usize>) -> Reply<()> {
    let ceiling = settings::default_threads(settings::available_threads());
    if maximum.is_some_and(|n| n == 0 || n > ceiling) {
        return Err(format!("Choisissez un nombre de 1 à {ceiling}."));
    }
    let desktop = app.state::<Desktop>();
    {
        let mut settings = desktop.settings.lock().unwrap();
        let mut next = *settings;
        next.max_threads = maximum;
        next.save(&desktop.paths.settings).map_err(explain)?;
        *settings = next;
    }
    open_engine(&app).map_err(explain)
}

#[tauri::command(async)]
fn open_data_dir(app: AppHandle) -> Reply<()> {
    let dir = app.state::<Desktop>().paths.data.clone();
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(explain)
}

#[tauri::command(async)]
fn open_licenses(app: AppHandle) -> Reply<()> {
    let dir = app.state::<Desktop>().paths.resources.join("licences");
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(explain)
}

/// Asks where to save a file produced by the interface.
#[tauri::command(async)]
fn save_file(app: AppHandle, request: Request<'_>) -> Reply<bool> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("contenu inattendu".into());
    };
    let name = request
        .headers()
        .get("x-file-name")
        .and_then(|value| value.to_str().ok())
        .map(|value| percent_encoding::percent_decode_str(value).decode_utf8_lossy())
        .and_then(|name| {
            Some(
                Path::new(name.as_ref())
                    .file_name()?
                    .to_string_lossy()
                    .into_owned(),
            )
        })
        .unwrap_or_else(|| "gazflow".into());
    let mut dialog = app.dialog().file().set_file_name(&name);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(target) = dialog.blocking_save_file() else {
        return Ok(false);
    };
    fs::write(target.into_path().map_err(explain)?, bytes).map_err(explain)?;
    Ok(true)
}

/// Starts or restarts the engine, then opens its interface in the window.
fn open_engine(app: &AppHandle) -> Result<()> {
    let desktop = app.state::<Desktop>();
    let mut current = desktop.engine.lock().unwrap();
    let generation = desktop.generation.fetch_add(1, Ordering::SeqCst) + 1;
    // Two engines must never share the study database.
    drop(current.take());
    let settings = *desktop.settings.lock().unwrap();
    let paths = &desktop.paths;
    let launch = Launch {
        program: paths
            .resources
            .join("moteur")
            .join(format!("gazflow-back{}", std::env::consts::EXE_SUFFIX)),
        interface: paths.resources.join("interface"),
        data: paths.data.clone(),
        log: paths.log.clone(),
        threads: settings.threads(settings::available_threads()),
        port: settings.port,
    };
    let handle = app.clone();
    let engine = Engine::start(&launch, move || {
        engine_stopped(&handle, generation);
    })?;
    if settings.port != Some(engine.port) {
        let mut stored = desktop.settings.lock().unwrap();
        stored.port = Some(engine.port);
        stored.save(&paths.settings)?;
    }
    let entrance = Url::parse(&engine.entrance())?;
    *current = Some(engine);
    drop(current);
    app.get_webview_window("main")
        .context("fenêtre fermée")?
        .navigate(entrance)?;
    Ok(())
}

/// Offers a restart when the engine ends without having been asked to.
fn engine_stopped(app: &AppHandle, generation: u64) {
    let desktop = app.state::<Desktop>();
    // A failure to start is reported by the caller, which holds the lock.
    if desktop.engine.lock().unwrap().is_none()
        || desktop.generation.load(Ordering::SeqCst) != generation
    {
        return;
    }
    let restart = app
        .dialog()
        .message(format!(
            "Le moteur de calcul s’est arrêté. Les études enregistrées sont conservées.\n\nJournal : {}",
            desktop.paths.log.display()
        ))
        .title("GazFlow")
        .kind(MessageDialogKind::Error)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Redémarrer le moteur".into(),
            "Quitter".into(),
        ))
        .blocking_show();
    if !restart {
        app.exit(1);
    } else if let Err(error) = open_engine(app) {
        report_failure(app, &error);
    }
}

fn report_failure(app: &AppHandle, error: &anyhow::Error) {
    let log = &app.state::<Desktop>().paths.log;
    let details = format!("{error:#}\n\nJournal : {}", log.display());
    eprintln!("{details}");
    app.dialog()
        .message(details)
        .title("Le moteur de calcul n’a pas démarré")
        .kind(MessageDialogKind::Error)
        .blocking_show();
    app.exit(1);
}

/// Copies the example network on the first opening only, so that a user who
/// removes it does not see it again.
fn prepare_data(paths: &Paths) -> Result<()> {
    if paths.data.exists() {
        return Ok(());
    }
    fs::create_dir_all(&paths.data)?;
    let examples = paths.resources.join("exemples");
    if !examples.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(examples)? {
        let entry = entry?;
        fs::copy(entry.path(), paths.data.join(entry.file_name()))?;
    }
    Ok(())
}

/// The window shows the local interface. Other addresses open in the browser.
fn stays_in_window(url: &Url) -> bool {
    match url.scheme() {
        "http" | "https" => matches!(url.host_str(), Some("127.0.0.1" | "tauri.localhost")),
        "tauri" | "about" | "blob" => true,
        _ => false,
    }
}

fn open_window(app: &AppHandle) -> Result<()> {
    let (link, popup) = (app.clone(), app.clone());
    let open = |app: &AppHandle, url: &Url| {
        if matches!(url.scheme(), "http" | "https") {
            let _ = app.opener().open_url(url.as_str(), None::<&str>);
        }
    };
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("GazFlow")
        .inner_size(1360.0, 860.0)
        .min_inner_size(900.0, 600.0)
        .maximized(true)
        .zoom_hotkeys_enabled(true)
        // File fields accept files dropped on them.
        .disable_drag_drop_handler()
        .on_document_title_changed(|window, title| {
            let _ = window.set_title(&title);
        })
        .on_navigation(move |url| {
            let stays = stays_in_window(url);
            if !stays {
                open(&link, url);
            }
            stays
        })
        .on_new_window(move |url, _| {
            open(&popup, &url);
            NewWindowResponse::Deny
        })
        .build()?;
    Ok(())
}

fn main() {
    let app = tauri::Builder::default()
        // First, so that a second opening shows the window instead of
        // starting another engine on the same database.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            desktop_settings,
            set_max_threads,
            open_data_dir,
            open_licenses,
            save_file
        ])
        .setup(|app| {
            let path = app.path();
            let paths = Paths {
                resources: path.resource_dir()?,
                // Local, not roaming: a study database must not follow a Windows profile.
                data: path.app_local_data_dir()?.join("donnees"),
                settings: path.app_config_dir()?.join("reglages.json"),
                log: path.app_log_dir()?.join("moteur.log"),
            };
            prepare_data(&paths)?;
            app.manage(Desktop {
                settings: Mutex::new(Settings::load(&paths.settings)),
                paths,
                engine: Mutex::new(None),
                generation: AtomicU64::new(0),
            });
            let handle = app.handle().clone();
            open_window(&handle)?;
            std::thread::spawn(move || {
                if let Err(error) = open_engine(&handle) {
                    report_failure(&handle, &error);
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("démarrage de GazFlow");
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            let desktop = app.state::<Desktop>();
            desktop.generation.fetch_add(1, Ordering::SeqCst);
            let engine = desktop.engine.lock().unwrap().take();
            drop(engine);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_local_interface_stays_in_the_window() {
        for (url, stays) in [
            ("http://127.0.0.1:40123/transient", true),
            ("tauri://localhost/index.html", true),
            ("http://tauri.localhost/", true),
            ("https://doi.org/10.3390/data2040040", false),
            ("http://127.0.0.1.exemple.fr/", false),
            ("file:///etc/passwd", false),
        ] {
            assert_eq!(stays_in_window(&Url::parse(url).unwrap()), stays, "{url}");
        }
    }
}
