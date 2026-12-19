//! Приложение-генератор зданий: окно Bevy с визуализацией и управлением.
//!
//! Собран из общих плагинов:
//! - [`GenerationControlsPlugin`] — горячие клавиши (`V`, `Ctrl+D`, `R`, `Shift + R`);
//! - [`CameraPlugin`](bevy_utils::cameras::CameraPlugin) — орбитальная и
//!   свободная камеры (`Tab`);
//! - [`BuildingPlugin`](buildings_generator::BuildingPlugin) — сцена и объекты;
//! - [`PresetSelectorPlugin`](bevy_utils::preset_selector::PresetSelectorPlugin)
//!   — окно выбора демо-пресетов (`Ctrl+S`).
//!
//! Для headless-использования этой же генерации обратитесь к крейту как к
//! библиотеке ([`buildings_generator::generation`]).

use std::path::PathBuf;

use bevy::prelude::*;
use bevy_utils::cameras::CameraPlugin;
use bevy_utils::preset_selector::{PresetSelectorPlugin, PresetWindowState};
use buildings_generator::BuildingPlugin;
use generation_core::{GenerationControlsPlugin, PointCloudRenderPlugin, PresetStore};

fn main() {
    use buildings_generator::generation::{BuildingConfig, BuildingPreset};
    let mut config = BuildingConfig::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let requested = if args.is_empty() {
        None
    } else {
        if args.len() != 2 || args[0] != "--preset" {
            eprintln!(
                "Usage: buildings-generator [--preset {}]",
                BuildingPreset::ALL.map(BuildingPreset::id).join("|"),
            );
            std::process::exit(2);
        }
        let id = if args[1] == "apartment" {
            "apartment-block"
        } else {
            &args[1]
        };
        let Some(preset) = BuildingPreset::ALL.into_iter().find(|p| p.id() == id) else {
            eprintln!("Unknown preset: {}", args[1]);
            std::process::exit(2);
        };
        config.preset = preset;
        Some(preset)
    };
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins.set(bevy_utils::asset_plugin!("assets")),
        PointCloudRenderPlugin,
        GenerationControlsPlugin::default(),
        CameraPlugin::new(Vec3::new(0.0, 3.0, 0.0), 60.0),
        BuildingPlugin { config },
        preset_selector_plugin("buildings"),
    ));
    if let Some(preset) = requested {
        let world = app.world_mut();
        let applied = {
            let mut store = world.resource_mut::<PresetStore>();
            store.clear();
            store.select(preset.id());
            store.selected.clone()
        };
        world.resource_mut::<PresetWindowState>().applied = applied;
    }
    app.run();
}

/// Плагин окна выбора пресетов категории `category`.
fn preset_selector_plugin(category: &'static str) -> PresetSelectorPlugin {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir.join("..").join("..");
    // Пресеты ищутся рядом с exe/в рабочем каталоге (переносимая сборка), а
    // путь сборочной машины остаётся запасным для `cargo run`.
    let roots = generation_core::presets::resolve_data_roots(
        category,
        workspace_root.join(generation_core::PRESETS_DIR),
        manifest_dir.join("settings"),
    );
    PresetSelectorPlugin {
        category,
        presets_root: roots.presets_root,
        settings_dir: roots.settings_dir,
    }
}
