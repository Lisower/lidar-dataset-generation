//! Отладочные gizmo-примитивы для визуализаций генераторов.
//!
//! Все координаты сцены в генераторах — Z-up. В мир Bevy (`Y` — вертикаль)
//! они переводятся функцией [`z_up_to_bevy`]. Накопитель [`DebugOverlay`]
//! собирает точки, траектории и стрелки, а [`DebugOverlay::draw`] рисует их
//! через [`Gizmos`] независимо от [`ViewMode`](generation_core::ViewMode).

use bevy::math::{Isometry3d, Vec3};
use bevy::prelude::*;

/// Перевести точку из Z-up координат генераторов в Y-up мир Bevy.
///
/// Горизонтальные оси: X → X, Y → −Z; вертикаль: Z → Y.
pub fn z_up_to_bevy(point: Vec3) -> Vec3 {
    Vec3::new(point.x, point.z, -point.y)
}

/// Точка отладочной визуализации (шар-маркер) в Z-up координатах.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebugPoint {
    pub position: Vec3,
    pub radius: f32,
    pub color: Color,
}

/// Ломаная отладочной визуализации в Z-up координатах.
#[derive(Debug, Clone, PartialEq)]
pub struct DebugPath {
    pub points: Vec<Vec3>,
    pub closed: bool,
    /// Подъём над поверхностью по Z, метры.
    pub lift: f32,
    pub color: Color,
}

/// Стрелка отладочной визуализации в Z-up координатах.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebugArrow {
    pub start: Vec3,
    pub end: Vec3,
    pub color: Color,
}

/// Накопленные примитивы отладочной визуализации.
///
/// Строится из данных генераторов (важные точки, стороны, траектории), затем
/// рисуется одним вызовом [`Self::draw`]. Это позволяет тестировать состав
/// оверлея без графического контекста.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DebugOverlay {
    pub points: Vec<DebugPoint>,
    pub paths: Vec<DebugPath>,
    pub arrows: Vec<DebugArrow>,
}

impl DebugOverlay {
    /// Добавить маркер-точку; некорректные координаты и радиус пропускаются.
    pub fn add_point(&mut self, position: Vec3, radius: f32, color: Color) {
        if position.is_finite() && radius.is_finite() && radius > 0.0 {
            self.points.push(DebugPoint {
                position,
                radius,
                color,
            });
        }
    }

    /// Добавить ломаную; менее двух корректных точек пропускается.
    pub fn add_path(
        &mut self,
        points: impl IntoIterator<Item = Vec3>,
        closed: bool,
        lift: f32,
        color: Color,
    ) {
        let points: Vec<Vec3> = points
            .into_iter()
            .filter(|point| point.is_finite())
            .collect();
        if points.len() >= 2 && lift.is_finite() {
            self.paths.push(DebugPath {
                points,
                closed,
                lift,
                color,
            });
        }
    }

    /// Добавить стрелку; нулевые и некорректные стрелки пропускаются.
    pub fn add_arrow(&mut self, start: Vec3, end: Vec3, color: Color) {
        if start.is_finite() && end.is_finite() && start.distance_squared(end) > 1e-8 {
            self.arrows.push(DebugArrow { start, end, color });
        }
    }

    /// Нарисовать накопленные примитивы в текущем кадре.
    pub fn draw(&self, gizmos: &mut Gizmos<'_, '_>) {
        for point in &self.points {
            let position = z_up_to_bevy(point.position);
            gizmos.sphere(
                Isometry3d::from_translation(position),
                point.radius,
                point.color,
            );
        }
        for path in &self.paths {
            let lift = Vec3::Y * path.lift;
            if path.closed {
                gizmos.lineloop(
                    path.points.iter().map(|point| z_up_to_bevy(*point) + lift),
                    path.color,
                );
            } else {
                gizmos.linestrip(
                    path.points.iter().map(|point| z_up_to_bevy(*point) + lift),
                    path.color,
                );
            }
        }
        for arrow in &self.arrows {
            gizmos.arrow(
                z_up_to_bevy(arrow.start),
                z_up_to_bevy(arrow.end),
                arrow.color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn z_up_axes_map_to_bevy_y_up() {
        assert_eq!(z_up_to_bevy(Vec3::X), Vec3::X);
        assert_eq!(z_up_to_bevy(Vec3::Y), Vec3::NEG_Z);
        assert_eq!(z_up_to_bevy(Vec3::Z), Vec3::Y);
        assert_eq!(
            z_up_to_bevy(Vec3::new(1.0, 2.0, 3.0)),
            Vec3::new(1.0, 3.0, -2.0)
        );
    }

    #[test]
    fn overlay_keeps_valid_shapes_only() {
        let mut overlay = DebugOverlay::default();
        overlay.add_point(Vec3::new(1.0, 2.0, 3.0), 0.5, Color::WHITE);
        overlay.add_point(Vec3::NAN, 0.5, Color::WHITE);
        overlay.add_path([Vec3::ZERO], false, 0.1, Color::WHITE);
        overlay.add_path([Vec3::ZERO, Vec3::X], true, 0.1, Color::WHITE);
        overlay.add_arrow(Vec3::ZERO, Vec3::ZERO, Color::WHITE);
        overlay.add_arrow(Vec3::ZERO, Vec3::Y, Color::WHITE);

        assert_eq!(overlay.points.len(), 1);
        assert_eq!(overlay.paths.len(), 1);
        assert!(overlay.paths[0].closed);
        assert_eq!(overlay.arrows.len(), 1);
    }
}
