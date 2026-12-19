//! Отладочная gizmo-визуализация важных точек и траекторий ландшафта.
//!
//! Источник данных — read-only API [`Landscape::points_of_interest`] и
//! [`Landscape::paths`]. Цвет кодирует тип точки/пути; маркеры и линии
//! рисуются поверх рельефа и воды независимо от `ViewMode`.

use bevy::prelude::*;
use bevy_utils::visuals::debug::DebugOverlay;

use crate::generation::{Landscape, LandscapePathKind, LandscapePointKind};

/// Цвет маркера важной точки ландшафта.
pub fn point_color(kind: LandscapePointKind) -> Color {
    match kind {
        LandscapePointKind::Hilltop => Color::srgb(1.0, 0.55, 0.1),
        LandscapePointKind::HighestPoint => Color::srgb(1.0, 0.92, 0.2),
        LandscapePointKind::LowestPoint => Color::srgb(0.65, 0.35, 1.0),
        LandscapePointKind::PondCenter => Color::srgb(0.1, 0.8, 1.0),
        LandscapePointKind::Waterfall => Color::srgb(0.8, 0.95, 1.0),
        LandscapePointKind::CanyonBottom => Color::srgb(1.0, 0.25, 0.25),
    }
}

/// Цвет линии траектории/контура ландшафта.
pub fn path_color(kind: LandscapePathKind) -> Color {
    match kind {
        LandscapePathKind::River => Color::srgb(0.15, 0.65, 1.0),
        LandscapePathKind::Ridge => Color::srgb(1.0, 0.65, 0.15),
        LandscapePathKind::Shore => Color::srgb(0.35, 0.95, 0.9),
        LandscapePathKind::Canyon => Color::srgb(1.0, 0.25, 0.45),
        LandscapePathKind::Ledge => Color::srgb(0.55, 0.95, 0.3),
    }
}

fn point_radius(kind: LandscapePointKind) -> f32 {
    match kind {
        LandscapePointKind::HighestPoint | LandscapePointKind::LowestPoint => 0.85,
        _ => 0.65,
    }
}

/// Добавить в оверлей важные точки и траектории ландшафта (Z-up).
pub fn add_landscape_debug(overlay: &mut DebugOverlay, landscape: &Landscape) {
    for point in landscape.points_of_interest() {
        overlay.add_point(
            point.position + Vec3::Z * 0.35,
            point_radius(point.kind),
            point_color(point.kind),
        );
    }
    for path in landscape.paths() {
        overlay.add_path(
            path.points.iter().copied(),
            path.closed,
            0.18,
            path_color(path.kind),
        );
    }
}

/// Собрать оверлей ландшафта без отрисовки (удобно для тестов).
pub fn landscape_debug_overlay(landscape: &Landscape) -> DebugOverlay {
    let mut overlay = DebugOverlay::default();
    add_landscape_debug(&mut overlay, landscape);
    overlay
}

/// Нарисовать важные точки и траектории ландшафта.
pub fn draw_landscape_debug(gizmos: &mut Gizmos<'_, '_>, landscape: &Landscape) {
    landscape_debug_overlay(landscape).draw(gizmos);
}

#[cfg(test)]
mod tests {
    use generation_core::Seed;

    use super::*;
    use crate::generation::landscape::generate;
    use crate::generation::preset::{LandscapePreset, resolve};

    #[test]
    fn river_overlay_has_points_and_paths() {
        let config = resolve(LandscapePreset::River, Seed::new(5));
        let landscape = generate(&config);
        let overlay = landscape_debug_overlay(&landscape);
        assert!(!overlay.points.is_empty());
        assert!(!overlay.paths.is_empty());
        assert!(overlay.points.iter().all(|p| p.position.is_finite()));
        assert!(
            overlay
                .paths
                .iter()
                .all(|p| p.points.iter().all(|point| point.is_finite()))
        );
        assert!(
            overlay
                .paths
                .iter()
                .any(|path| path.color == path_color(LandscapePathKind::River))
        );
    }
}
