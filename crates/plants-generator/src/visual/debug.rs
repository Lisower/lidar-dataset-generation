//! Отладочная gizmo-визуализация сцены растений.
//!
//! Для каждого растения и пучка травы рисуется маркер основания и стрелка
//! направления (локальная ось +X, повёрнутая на `rotation`). Полезно для
//! проверки расстановки и ориентации объектов.

use bevy::prelude::*;
use bevy_utils::visuals::debug::DebugOverlay;

use crate::generation::{PlantScene, PlantType};

const TREE_COLOR: Color = Color::srgb(0.35, 1.0, 0.45);
const BUSH_COLOR: Color = Color::srgb(0.65, 0.95, 0.3);
const GRASS_COLOR: Color = Color::srgb(0.95, 0.95, 0.25);

/// Добавить в оверлей маркеры и стрелки ориентации всех объектов сцены.
pub fn add_plants_debug(overlay: &mut DebugOverlay, scene: &PlantScene) {
    let plant_type = scene.preset.plant_type();
    let color = match plant_type {
        PlantType::Tree => TREE_COLOR,
        PlantType::Bush => BUSH_COLOR,
        PlantType::Grass => GRASS_COLOR,
    };
    for placed in &scene.plants {
        let base = placed.position.extend(0.0) + Vec3::Z * 0.15;
        let forward = Quat::from_rotation_z(placed.rotation) * Vec3::X;
        let length = (placed.plant.height * 0.35).clamp(0.8, 4.0);
        overlay.add_point(base, 0.22, color);
        overlay.add_arrow(base, base + forward * length, color);
    }
    for placed in &scene.tufts {
        let base = placed.position.extend(0.0) + Vec3::Z * 0.05;
        let forward = Quat::from_rotation_z(placed.rotation) * Vec3::X;
        let length = (placed.tuft.height * 0.6).clamp(0.25, 2.0);
        overlay.add_point(base, 0.10, color);
        overlay.add_arrow(base, base + forward * length, color);
    }
}

/// Собрать оверлей сцены растений без отрисовки (удобно для тестов).
pub fn plants_debug_overlay(scene: &PlantScene) -> DebugOverlay {
    let mut overlay = DebugOverlay::default();
    add_plants_debug(&mut overlay, scene);
    overlay
}

/// Нарисовать маркеры и стрелки ориентации растений.
pub fn draw_plants_debug(gizmos: &mut Gizmos<'_, '_>, scene: &PlantScene) {
    plants_debug_overlay(scene).draw(gizmos);
}

#[cfg(test)]
mod tests {
    use generation_core::Seed;

    use super::*;
    use crate::generation::{GenerationMode, PlantPreset, PlantScene, resolve};

    #[test]
    fn overlay_has_marker_and_arrow_for_every_plant() {
        let config = resolve(PlantPreset::DeciduousTree, Seed::new(1));
        let scene = PlantScene::generate(&config, GenerationMode::Single);
        let overlay = plants_debug_overlay(&scene);
        assert!(!scene.plants.is_empty());
        assert_eq!(overlay.points.len(), scene.plants.len() + scene.tufts.len());
        assert_eq!(overlay.arrows.len(), scene.plants.len() + scene.tufts.len());
        assert!(overlay.arrows.iter().all(|a| a.end.is_finite()));
    }
}
