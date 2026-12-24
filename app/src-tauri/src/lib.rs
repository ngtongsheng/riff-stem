mod app_settings;
mod cache_folder;
mod cache_use;
mod catalog;
#[cfg(test)]
mod catalog_tests;
mod catch_panic;
mod commands;
mod export;
#[cfg(test)]
mod export_tests;
mod export_turns;
mod gpu;
mod model_download;
mod placement;
#[cfg(test)]
mod preview_fixture;
mod queue;
mod song_source;
mod split_settings;
mod state;
mod stem_audio;
mod user_path;
mod worker;
#[cfg(test)]
mod worker_tests;

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tauri::{App, Emitter, Manager, Window, WindowEvent};

use crate::cache_folder::CacheFolder;
use crate::cache_use::CacheGate;
use crate::export_turns::ExportTurns;
use crate::model_download::{AppBackend, Downloads};
use crate::queue::Queue;

/// How long closing the window waits for the running song to stop (D19).
const CLOSE_LIMIT: Duration = Duration::from_secs(5);

/// How long it then waits for an export to finish the file it is on, or for the cache to be cleared. Long, because
/// stopping halfway leaves a `.part` file or half a cache folder, and nobody sees the wait.
const DISK_LIMIT: Duration = Duration::from_secs(60);

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(set_up)
        .on_window_event(on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::add_songs,
            commands::remove_song,
            commands::split,
            commands::cancel_all,
            commands::mark_song_ready,
            commands::set_split_settings,
            commands::set_save_to,
            commands::list_models,
            commands::download_model,
            commands::remove_model,
            cache_folder::cache_info,
            cache_folder::set_cache_folder,
            cache_folder::open_cache_folder,
            cache_folder::clear_cache,
            gpu::gpu_info,
            stem_audio::stem_audio,
            export::export_song,
        ])
        .run(tauri::generate_context!())
}

fn set_up(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let settings = sstem_batch::settings::config_dir()?.join(app_settings::FILE);
    let music = app.path().audio_dir().or_else(|_| app.path().home_dir())?;
    let (window, states) = mpsc::channel();
    let queue = Queue::new(settings, music.join("Stems"), window);
    let folder = CacheFolder::settle(queue.cache_folder())?;
    let downloads = Downloads::default();
    let for_runs = downloads.clone();
    worker::start(queue.clone(), folder.cache().clone(), move || {
        AppBackend(for_runs.clone())
    })?;
    app.manage(folder);
    app.manage(CacheGate::default());
    app.manage(downloads);
    app.manage(ExportTurns::default());
    // Its own thread, so that nobody holds the queue while the window takes a state.
    let app_handle = app.handle().clone();
    thread::spawn(move || {
        for state in states {
            // Fails only once the window is gone, when nothing needs the state.
            let _ = app_handle.emit("state", state);
        }
    });
    app.manage(queue);
    Ok(())
}

fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        // The press is answered at once; what has to end first ends unseen. A window that cannot be hidden closes later.
        let _ = window.hide();
        let app = window.app_handle().clone();
        thread::spawn(move || {
            app.state::<Queue>().close(CLOSE_LIMIT);
            app.state::<ExportTurns>().close(DISK_LIMIT);
            app.state::<CacheGate>().close(DISK_LIMIT);
            app.exit(0);
        });
    }
}
