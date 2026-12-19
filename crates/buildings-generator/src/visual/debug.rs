//! Отладочная gizmo-визуализация здания.
//!
//! Стрелки показывают наружу от каждой стороны здания (фасад входа
//! подсвечен), маркеры — важные элементы: вход, окна, двери, балконы и т.п.
//! Геометрия строится в Z-up координатах здания и может быть преобразована
//! в мир территории через [`add_building_debug`].

use bevy::prelude::*;
use bevy_utils::visuals::debug::DebugOverlay;

use crate::generation::{Building, BuildingElementKind, Facade};

/// Цвет стрелки главного (входного) фасада.
pub const FRONT_ARROW_COLOR: Color = Color::srgb(1.0, 0.72, 0.1);
/// Цвет стрелок остальных сторон.
pub const SIDE_ARROW_COLOR: Color = Color::srgb(0.2, 0.8, 0.95);
/// Цвет маркеров окон.
pub const WINDOW_COLOR: Color = Color::srgb(0.25, 0.9, 1.0);
/// Цвет маркеров дверей и ворот.
pub const DOOR_COLOR: Color = Color::srgb(1.0, 0.9, 0.25);
/// Цвет маркеров балконов и навесов.
pub const BALCONY_COLOR: Color = Color::srgb(1.0, 0.4, 0.85);
/// Цвет маркеров труб и финиалов.
pub const ROOFTOP_COLOR: Color = Color::srgb(1.0, 0.55, 0.2);
/// Цвет маркеров крыш, парапетов и опор.
pub const STRUCTURE_COLOR: Color = Color::srgb(0.55, 0.95, 0.4);

fn element_marker(kind: BuildingElementKind) -> Option<(Color, f32)> {
    match kind {
        BuildingElementKind::Window
        | BuildingElementKind::GableWindow
        | BuildingElementKind::Skylight
        | BuildingElementKind::DormerWindow
        | BuildingElementKind::BalconyWindow => Some((WINDOW_COLOR, 0.22)),
        BuildingElementKind::Door | BuildingElementKind::Gate => Some((DOOR_COLOR, 0.28)),
        BuildingElementKind::Balcony | BuildingElementKind::Canopy => Some((BALCONY_COLOR, 0.25)),
        BuildingElementKind::Chimney | BuildingElementKind::RoofFinial => {
            Some((ROOFTOP_COLOR, 0.25))
        }
        BuildingElementKind::Roof | BuildingElementKind::Parapet | BuildingElementKind::Support => {
            Some((STRUCTURE_COLOR, 0.20))
        }
        BuildingElementKind::Other => None,
    }
}

/// Добавить в оверлей стрелки сторон и маркеры элементов здания.
///
/// `transform` переводит локальную Z-up точку здания в целевую Z-up систему
/// (например, мировые координаты размещённого здания на территории).
pub fn add_building_debug(
    overlay: &mut DebugOverlay,
    building: &Building,
    transform: impl Fn(Vec3) -> Vec3,
) {
    let arrow_len = (building.size.x.min(building.size.y) * 0.28).clamp(1.8, 4.5);
    for facade in Facade::ALL {
        let outward = facade.outward();
        let half = outward.abs().dot(building.size) * 0.5;
        let start = outward * (half + 0.15) + Vec3::Z * 0.25;
        let end = start + outward * arrow_len;
        let color = if facade == building.front_facade() {
            FRONT_ARROW_COLOR
        } else {
            SIDE_ARROW_COLOR
        };
        overlay.add_arrow(transform(start), transform(end), color);
    }

    // Всегда показываем вход/передний край, даже если дверь не выделена.
    overlay.add_point(
        transform(building.front_position() + Vec3::Z * 0.15),
        0.32,
        FRONT_ARROW_COLOR,
    );

    for element in building.elements() {
        if let Some((color, radius)) = element_marker(element.kind) {
            overlay.add_point(transform(element.position()), radius, color);
        }
    }
}

/// Собрать оверлей здания в его локальных Z-up координатах.
pub fn building_debug_overlay(building: &Building) -> DebugOverlay {
    let mut overlay = DebugOverlay::default();
    add_building_debug(&mut overlay, building, |point| point);
    overlay
}

/// Нарисовать стрелки сторон и маркеры элементов здания.
pub fn draw_building_debug(gizmos: &mut Gizmos<'_, '_>, building: &Building) {
    building_debug_overlay(building).draw(gizmos);
}

/// Нарисовать здание после преобразования его Z-up координат.
pub fn draw_building_debug_transformed(
    gizmos: &mut Gizmos<'_, '_>,
    building: &Building,
    transform: impl Fn(Vec3) -> Vec3,
) {
    let mut overlay = DebugOverlay::default();
    add_building_debug(&mut overlay, building, transform);
    overlay.draw(gizmos);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generation::{Building, BuildingConfig};

    #[test]
    fn building_overlay_has_all_sides_and_element_markers() {
        let building = Building::generate(&BuildingConfig::default());
        let overlay = building_debug_overlay(&building);
        assert_eq!(overlay.arrows.len(), Facade::ALL.len());
        assert!(
            overlay
                .arrows
                .iter()
                .any(|arrow| arrow.color == FRONT_ARROW_COLOR)
        );
        assert!(
            overlay
                .arrows
                .iter()
                .filter(|arrow| arrow.color == SIDE_ARROW_COLOR)
                .count()
                == Facade::ALL.len() - 1
        );
        assert!(!overlay.points.is_empty());
        assert!(overlay.points.iter().any(|p| p.color == WINDOW_COLOR));
        assert!(
            overlay
                .arrows
                .iter()
                .all(|a| a.start.is_finite() && a.end.is_finite())
        );
    }
}
