//! Десктопный раннер датасетов LiDAR.
//!
//! Бэкенд Tauri-приложения: генерирует территории, сканирует их и сохраняет
//! наблюдения с разметкой классов и статистикой. Вся чистая логика живёт в [`dataset`] и не зависит от
//! `AppHandle`, поэтому тестируется обычным `cargo test`.

#[cfg(feature = "desktop")]
pub mod commands;
pub mod dataset;
pub mod error;
pub mod state;

#[cfg(feature = "desktop")]
use tauri::Manager;

#[cfg(feature = "desktop")]
use crate::state::{AppPaths, AppState};

/// Запустить десктопное приложение.
///
/// `generate_context!` держится только здесь, чтобы юнит-тесты чистой логики
/// не зависели от наличия собранного фронтенда (`ui/dist`).
#[cfg(feature = "desktop")]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let resource_dir = app.path().resource_dir().ok();
            let env_override = AppPaths::env_override(
                std::env::var_os("LIDAR_PRESETS_ROOT").map(Into::into),
                std::env::var_os("LIDAR_PRESETS").map(Into::into),
            );
            let paths = AppPaths::resolve(resource_dir, env_override);
            match &paths.presets_root {
                Some(root) => eprintln!("presets_root: {}", root.display()),
                None => eprintln!(
                    "presets_root не найден: генерация будет недоступна до появления каталога presets/"
                ),
            }
            app.manage(AppState::new(paths));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::terrain_catalog,
            commands::generate_dataset,
            commands::catalog,
            commands::point_classes,
            commands::default_output_dir,
            commands::preview_generation,
            commands::start_generation,
            commands::cancel_generation,
        ])
        .run(tauri::generate_context!())
        .expect("не удалось запустить приложение");
}
