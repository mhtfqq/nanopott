mod commands;
mod images;
mod state;

use nanopott_core::{AppConfig, ProxyCache};
use state::SharedState;
use std::sync::Arc;
use tauri::RunEvent;
use tokio::sync::Semaphore;

/// A decoded 24 MP photo needs about 70 MB, so only a few are decoded at the same time.
const MAX_PARALLEL_IMAGES: usize = 6;

pub fn run() {
    let previews = ProxyCache::new(AppConfig::default_cache_dir().join("previews"))
        .or_else(|_| ProxyCache::new(std::env::temp_dir().join("nanopott-previews")))
        .expect("no writable folder for the preview cache");
    let state = SharedState::new(AppConfig::load_default(), previews);

    let image_state = state.clone();
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    let image_slots = Arc::new(Semaphore::new(threads.clamp(2, MAX_PARALLEL_IMAGES)));

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state.clone())
        .register_asynchronous_uri_scheme_protocol("npimg", move |_ctx, request, responder| {
            let state = image_state.clone();
            let slots = image_slots.clone();
            let path = request.uri().path().to_string();
            tauri::async_runtime::spawn(async move {
                let slot = slots.acquire_owned().await;
                tauri::async_runtime::spawn_blocking(move || {
                    let _slot = slot;
                    responder.respond(images::serve(&state, &path));
                });
            });
        })
        .invoke_handler(tauri::generate_handler![
            commands::cancel_active_operation,
            commands::get_config,
            commands::save_config,
            commands::set_output_dir,
            commands::probe_copy_capability,
            commands::scan_source_folder,
            commands::run_dedup,
            commands::run_burst_detection,
            commands::set_photo_culling,
            commands::auto_cull_bursts,
            commands::cull_single_burst,
            commands::auto_reject_duplicates,
            commands::export_proxies_batch,
            commands::warm_thumbnails_cache,
            commands::copy_photo_m,
            commands::undo_last_copy,
            commands::estimate_savings,
            commands::pack_npot_archive,
            commands::inspect_npot_archive,
            commands::extract_npot_entry,
            commands::verify_npot_archive,
            commands::restore_npot_archive,
        ])
        .build(tauri::generate_context!())
        .expect("error while starting NanoPott");

    app.run(move |_app, event| {
        if matches!(event, RunEvent::Exit) {
            state.save_now();
        }
    });
}
