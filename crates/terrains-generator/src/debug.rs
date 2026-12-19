//! Отладочная gizmo-визуализация территории.
//!
//! Собирает в одном оверлее все read-only данные [`TerrainScene`]:
//! важные точки и траектории ландшафта, входы и стороны зданий, направления
//! деревьев/кустов, а также траектории дорог. Координаты — Z-up мира
//! территории.

use bevy::prelude::*;
use bevy_utils::visuals::debug::DebugOverlay;
use buildings_generator::visual::debug::add_building_debug;
use landscapes_generator::visual::debug::add_landscape_debug;

use crate::landmarks::{SceneObjectKind, TerrainPointKind};
use crate::scene::TerrainScene;

/// Цвет маркера входа здания.
pub const BUILDING_ENTRANCE_COLOR: Color = Color::srgb(1.0, 0.92, 0.25);
/// Цвет стрелки направления дерева.
pub const TREE_ARROW_COLOR: Color = Color::srgb(0.35, 1.0, 0.45);
/// Цвет стрелки направления куста.
pub const BUSH_ARROW_COLOR: Color = Color::srgb(0.65, 0.95, 0.3);
/// Цвет траектории дороги.
pub const ROAD_PATH_COLOR: Color = Color::srgb(1.0, 0.82, 0.35);

/// Добавить в оверлей все отладочные элементы территории (Z-up).
pub fn add_terrain_debug(overlay: &mut DebugOverlay, scene: &TerrainScene) {
    // Вода/рельеф: важные точки и пути ландшафта.
    add_landscape_debug(overlay, &scene.landscape);

    // Входы зданий (остальные точки ландшафта уже добавлены выше).
    for point in scene.points_of_interest() {
        if matches!(point.kind, TerrainPointKind::BuildingEntrance) {
            overlay.add_point(
                point.position + Vec3::Z * 0.3,
                0.38,
                BUILDING_ENTRANCE_COLOR,
            );
        }
    }

    // Здания: стрелки всех сторон, вход и маркеры элементов.
    for placed in &scene.buildings {
        add_building_debug(overlay, &placed.building, |local| {
            placed.local_to_world(local)
        });
    }

    // Ориентация деревьев и кустов; траву пропускаем, чтобы не перегружать
    // оверлей тысячами стрелок на поле.
    for pose in scene.object_poses() {
        let (length, color) = match pose.kind {
            SceneObjectKind::Tree => ((2.4 * pose.scale).max(1.2), TREE_ARROW_COLOR),
            SceneObjectKind::Bush => ((1.5 * pose.scale).max(0.8), BUSH_ARROW_COLOR),
            SceneObjectKind::Grass | SceneObjectKind::Building => continue,
        };
        let start = pose.position + Vec3::Z * 0.15;
        overlay.add_arrow(start, start + pose.forward() * length, color);
    }

    // Дороги: центр траектории поверх рельефа.
    for road in scene.road_paths() {
        overlay.add_path(road.points, false, 0.2, ROAD_PATH_COLOR);
    }
}

/// Собрать оверлей территории без отрисовки (удобно для тестов).
pub fn terrain_debug_overlay(scene: &TerrainScene) -> DebugOverlay {
    let mut overlay = DebugOverlay::default();
    add_terrain_debug(&mut overlay, scene);
    overlay
}

/// Нарисовать отладочный оверлей территории.
pub fn draw_terrain_debug(gizmos: &mut Gizmos<'_, '_>, scene: &TerrainScene) {
    terrain_debug_overlay(scene).draw(gizmos);
}

#[cfg(test)]
mod tests {
    use generation_core::Seed;

    use super::*;
    use crate::generate;
    use crate::preset::TerrainPreset;

    #[test]
    fn river_overlay_has_points_paths_and_object_arrows() {
        let scene = generate(TerrainPreset::River, Seed::new(5));
        let overlay = terrain_debug_overlay(&scene);
        assert!(!overlay.points.is_empty());
        assert!(!overlay.paths.is_empty());
        assert!(!overlay.arrows.is_empty());
        assert!(overlay.points.iter().all(|p| p.position.is_finite()));
        assert!(
            overlay
                .paths
                .iter()
                .all(|path| path.points.iter().all(|p| p.is_finite()))
        );
        assert!(
            overlay
                .arrows
                .iter()
                .all(|a| a.start.is_finite() && a.end.is_finite())
        );
    }
}
