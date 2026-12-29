//! The window's side of the app: hands requests to the core and tells the window what changed.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::{bail, ensure, Context, Result};
use core3d::catalogue::PackState;
use core3d::engines::Tools;
use core3d::jobs::{Job, Request, Runner, Setup, State as JobState};
use core3d::library::Item;
use core3d::settings::Settings;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::ipc::InvokeBody;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent, Wry};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};
use tauri_plugin_opener::OpenerExt;

/// Tests set this to keep their gallery and settings away from the real ones.
const HOME_VARIABLE: &str = "REAL_GENERATOR_HOME";
/// Marks the project folder, where the engines are.
const PROJECT_MARK: &str = "scripts/setup-engine.ps1";
/// How long closing waits for an engine to stop.
const STOP_TIME: Duration = Duration::from_secs(5);
const PICTURE_ENDINGS: &[&str] = if cfg!(windows) {
    &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif", "heic", "heif", "avif"]
} else {
    &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif"]
};
/// Carries the name of a pasted picture, percent-encoded because headers are plain ASCII.
const NAME_HEADER: &str = "picture-name";

/// Errors reach the window as one readable sentence.
type Answer<T> = std::result::Result<T, String>;

fn answer<T>(result: Result<T>) -> Answer<T> {
    result.map_err(|error| format!("{error:#}"))
}

#[derive(Serialize)]
struct Overview {
    settings: Settings,
    packs: Vec<PackState>,
    missing_builds: Vec<String>,
    items: Vec<Item>,
    jobs: Vec<Job>,
}

#[tauri::command(async)]
fn overview(runner: State<Runner>) -> Overview {
    Overview {
        settings: runner.settings(),
        packs: runner.packs(),
        missing_builds: runner.missing_builds(),
        items: runner.library().list(),
        jobs: runner.jobs(),
    }
}

#[tauri::command(async)]
fn submit(runner: State<Runner>, request: Request) -> Answer<u64> {
    answer(runner.submit(request))
}

#[tauri::command(async)]
fn cancel(runner: State<Runner>, id: u64) {
    runner.cancel(id);
}

#[tauri::command(async)]
fn forget(runner: State<Runner>, id: u64) {
    runner.forget(id);
}

#[tauri::command(async)]
fn save_settings(app: AppHandle, runner: State<Runner>, settings: Settings) -> Answer<()> {
    answer(runner.change_settings(settings).and_then(|_| allow_library(&app, &runner)))
}

#[tauri::command(async)]
fn add_picture(runner: State<Runner>, path: PathBuf) -> Answer<Item> {
    answer(runner.library().add_picture(&path))
}

/// A picture pasted from the clipboard. Its bytes come as they are: as a list of numbers, a big photo takes seconds.
#[tauri::command(async)]
fn paste_picture(runner: State<Runner>, request: tauri::ipc::Request) -> Answer<Item> {
    let save = || {
        let InvokeBody::Raw(bytes) = request.body() else { bail!("The clipboard holds no picture") };
        let name = request.headers().get(NAME_HEADER).context("the picture has no name")?.to_str()?;
        let name = percent_encoding::percent_decode_str(name).decode_utf8()?;
        let file = std::env::temp_dir().join(format!("pasted-{}", std::process::id()));
        std::fs::write(&file, bytes)?;
        let item = runner.library().add_picture(&file).and_then(|item| runner.library().rename(&item.id, &name));
        std::fs::remove_file(&file)?;
        item
    };
    answer(save())
}

/// Belongs to the window, so it stays in front of it.
fn dialog(window: &WebviewWindow) -> FileDialogBuilder<Wry> {
    window.dialog().file().set_parent(window)
}

#[tauri::command(async)]
fn choose_picture(window: WebviewWindow, runner: State<Runner>) -> Answer<Option<Item>> {
    let Some(file) = dialog(&window).add_filter("Pictures", PICTURE_ENDINGS).blocking_pick_file() else {
        return Ok(None);
    };
    answer(file.into_path().context("not a file").and_then(|path| runner.library().add_picture(&path)).map(Some))
}

#[tauri::command(async)]
fn choose_folder(window: WebviewWindow, start: PathBuf) -> Answer<Option<PathBuf>> {
    let folder = dialog(&window).set_directory(start).blocking_pick_folder();
    answer(folder.map(|f| f.into_path().context("not a folder")).transpose())
}

#[tauri::command(async)]
fn rename_item(runner: State<Runner>, id: String, name: String) -> Answer<Item> {
    answer(runner.library().rename(&id, &name))
}

#[tauri::command(async)]
fn choose_version(runner: State<Runner>, id: String, version: usize) -> Answer<Item> {
    answer(runner.library().choose(&id, version))
}

#[tauri::command(async)]
fn delete_item(runner: State<Runner>, id: String) -> Answer<()> {
    let in_use = runner.jobs().iter().any(|j| {
        j.item.as_ref() == Some(&id) && matches!(j.state, JobState::Waiting | JobState::Working)
    });
    answer((|| {
        ensure!(!in_use, "This is being worked on. Cancel the work first");
        runner.library().delete(&id)
    })())
}

/// Asks where to save the chosen version. Returns the file, or nothing when the user backs out.
#[tauri::command(async)]
fn export_model(window: WebviewWindow, runner: State<Runner>, id: String) -> Answer<Option<PathBuf>> {
    let library = runner.library();
    let name = answer(library.get(&id))?.name;
    let picked = dialog(&window).add_filter("3D model", &["glb"]).set_file_name(file_name(&name)).blocking_save_file();
    let Some(file) = picked else { return Ok(None) };
    answer(file.into_path().context("not a file").and_then(|path| {
        library.export(&id, &path)?;
        Ok(Some(path))
    }))
}

/// The name without anything Windows does not allow in file names.
fn file_name(name: &str) -> String {
    let clean: String = name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).collect();
    let clean = clean.trim().trim_end_matches('.');
    format!("{}.glb", if clean.is_empty() { "model" } else { clean })
}

#[tauri::command(async)]
fn show_item(app: AppHandle, runner: State<Runner>, id: String) -> Answer<()> {
    let show = || -> Result<()> {
        let library = runner.library();
        let file = library.get(&id)?.model.map_or("picture.png".into(), |m| m.versions[m.chosen].glb.clone());
        Ok(app.opener().reveal_item_in_dir(library.path(&id)?.join(file))?)
    };
    answer(show())
}

#[tauri::command(async)]
fn show_file(app: AppHandle, path: PathBuf) -> Answer<()> {
    answer(app.opener().reveal_item_in_dir(path).map_err(Into::into))
}

#[tauri::command(async)]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// Lets the window load pictures and models from the gallery folder, and nothing else.
fn allow_library(app: &AppHandle, runner: &Runner) -> Result<()> {
    let folder = runner.settings().library_folder;
    std::fs::create_dir_all(&folder)?;
    Ok(app.asset_protocol_scope().allow_directory(folder, true)?)
}

/// Where the app was built, or nothing when it runs from a release, wherever that was unpacked.
fn project_folder(programs: &Path) -> Option<&Path> {
    if Tools::is_release(programs) {
        return None;
    }
    programs.ancestors().find(|f| f.join(PROJECT_MARK).exists())
}

/// A release keeps everything beside the app, so it is easy to find, move and delete. Where that
/// folder is read-only, the user's own app folder has to do.
fn release_home(app: &tauri::App, programs: &Path) -> Result<PathBuf> {
    let probe = programs.join(format!(".write-test-{}", std::process::id()));
    if std::fs::write(&probe, []).is_ok() {
        std::fs::remove_file(probe)?;
        return Ok(programs.to_path_buf());
    }
    let folder = app.path().app_local_data_dir()?;
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

fn main() {
    // On NVIDIA cards, WebKit's fast path to the screen often leaves the window empty.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let programs = std::env::current_exe()?.parent().map(Path::to_path_buf).unwrap_or_default();
            let project = project_folder(&programs);
            let home = match (std::env::var_os(HOME_VARIABLE), project) {
                (Some(folder), _) => folder.into(),
                (None, Some(project)) => project.to_path_buf(),
                (None, None) => release_home(app, &programs)?,
            };
            let tools = match project {
                Some(project) => Tools::in_project(project, &programs),
                None => Tools::in_release(&home, &programs),
            };
            let handle = app.handle().clone();
            let setup = Setup { home, tools };
            let runner = Runner::start(setup, move |jobs| {
                let _ = handle.emit("jobs", jobs);
            });
            allow_library(app.handle(), &runner)?;
            app.manage(runner);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing would throw away the work under way, so the window asks first.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<Runner>().is_busy() {
                    api.prevent_close();
                    let _ = window.emit("closing", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            overview, submit, cancel, forget, save_settings, add_picture, paste_picture, choose_picture,
            choose_folder, rename_item, choose_version, delete_item, export_model, show_item, show_file, quit
        ])
        .build(tauri::generate_context!())
        .expect("the window could not be created");
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            // No engine may keep running, and filling the graphics card, without the app.
            let runner = app.state::<Runner>();
            runner.cancel_all();
            let start = Instant::now();
            while runner.is_busy() && start.elapsed() < STOP_TIME {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::file_name;

    #[test]
    fn file_names_are_safe_for_windows() {
        assert_eq!(file_name("Ein \"alter\" Stuhl: 1/2?"), "Ein alter Stuhl 12.glb");
        assert_eq!(file_name("..."), "model.glb");
        assert_eq!(file_name("Stuhl."), "Stuhl.glb");
    }
}
