#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod clipboard;
mod commands;
mod state;
use dropkit_engine::{model::Status, scheduler::Scheduler, storage::Store};
use state::{Host, Settings};
use std::sync::{Arc, Mutex};
use tauri::{DragDropEvent, Emitter, Manager, WindowEvent};
use tauri_plugin_notification::NotificationExt;

fn main() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main")
                && let Err(e) = w.unminimize().and_then(|_| w.set_focus())
            {
                tracing::warn!(error=%e,"activation failed")
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let root = app.path().app_local_data_dir()?;
            #[cfg(debug_assertions)]
            let root = if let Ok(id) = std::env::var("DROPKIT_TEST_SESSION") {
                std::env::temp_dir().join(format!("dropkit-test-{}", uuid::Uuid::parse_str(&id)?))
            } else {
                root
            };
            std::fs::create_dir_all(&root)?;
            let db = Store::open(&root.join("dropkit.sqlite"))?;
            let media: Option<dropkit_engine::media::Identity> = db.read_config("media")?;
            if let Some(m) = media {
                match dropkit_engine::media::Engine::detect(&m.directory, Some(&m)) {
                    Ok(e) => dropkit_engine::media::set(Some(e)),
                    Err(e) => tracing::warn!(code=?e.code,"media needs reauthorization"),
                }
            }
            let settings: Settings = db.read_config("settings")?;
            settings.validate()?;
            let handle = app.handle().clone();
            let queue = tauri::async_runtime::block_on(async {
                Scheduler::new(db, settings.concurrency, move |finished| {
                    if let Err(e) = handle.emit("queue", finished) {
                        tracing::warn!(error=%e,"queue event")
                    }
                    if let Some(Status::Completed | Status::Failed) = finished
                        && let Some(host) = handle.try_state::<Host>()
                        && host.prefs().notifications
                        && host.queue.is_idle()
                    {
                        let msg = if host.zh() {
                            "队列已结束，请查看处理结果。"
                        } else {
                            "Queue finished. Review your results."
                        };
                        if let Err(e) = handle
                            .notification()
                            .builder()
                            .title("DropKit")
                            .body(msg)
                            .show()
                        {
                            tracing::warn!(error=%e,"notification")
                        }
                    }
                })
            });
            let host = Host {
                queue,
                grants: Arc::default(),
                settings: Arc::new(Mutex::new(settings.clone())),
                preview: Arc::new(tokio::sync::Semaphore::new(1)),
                cache: root.join("thumbnails"),
            };
            if let Some(p) = settings.directory.clone() {
                host.grants().outputs.insert(p);
            }
            if settings.start_maximized
                && let Some(w) = app.get_webview_window("main")
            {
                let _ = w.maximize();
            }
            app.manage(host);
            Ok(())
        })
        .on_window_event(|window, event| {
            let Some(host) = window.try_state::<Host>() else {
                return;
            };
            match event {
                WindowEvent::DragDrop(dd) => {
                    let r = match dd {
                        DragDropEvent::Enter { .. } => window.emit("hover", true),
                        DragDropEvent::Leave => window.emit("hover", false),
                        DragDropEvent::Drop { paths, .. } => {
                            window.emit("selection", host.grant(paths.clone()))
                        }
                        _ => Ok(()),
                    };
                    if let Err(e) = r {
                        tracing::warn!(error=%e,"drop event")
                    }
                }
                WindowEvent::CloseRequested { api, .. } if !host.queue.is_idle() => {
                    api.prevent_close();
                    if let Err(e) = window.emit("confirm-exit", ()) {
                        tracing::warn!(error=%e,"close event")
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::init,
            commands::import_flow,
            commands::export_flow,
            commands::validate_flow,
            commands::examples,
            commands::pause_queue,
            commands::search,
            commands::usage,
            commands::diagnostics,
            commands::priority,
            commands::mapping,
            commands::configure_media,
            commands::pick,
            clipboard::paste,
            commands::scan,
            commands::save,
            commands::output,
            commands::inspect_files,
            commands::preview,
            commands::submit,
            commands::retry,
            commands::active,
            commands::retry_storage,
            commands::history,
            commands::cancel,
            commands::clear_history,
            commands::clear_cache,
            commands::reveal,
            quit
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("DropKit startup failed: {e}");
        std::process::exit(1)
    }
}

#[tauri::command]
async fn quit(app: tauri::AppHandle, host: tauri::State<'_, Host>) -> dropkit_engine::Result<()> {
    host.queue.shutdown()?;
    while !host.queue.is_idle() {
        if let Some(e) = host.queue.storage_error() {
            return Err(e);
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await
    }
    app.exit(0);
    Ok(())
}
