use bevy::math::{Affine3A, Vec3};

use super::{Building, Facade, Part};

/// Landmarks useful for scanning and scene composition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildingElementKind {
    Window,
    GableWindow,
    Skylight,
    DormerWindow,
    BalconyWindow,
    Door,
    Gate,
    Balcony,
    Roof,
    Canopy,
    Chimney,
    Parapet,
    Support,
    RoofFinial,
    Other,
}

impl BuildingElementKind {
    pub fn is_window(self) -> bool {
        matches!(
            self,
            Self::Window
                | Self::GableWindow
                | Self::Skylight
                | Self::DormerWindow
                | Self::BalconyWindow
        )
    }
}

/// A part transformed into building-local coordinates (XY ground, +Z up).
#[derive(Debug, Clone, Copy)]
pub struct BuildingElement<'a> {
    pub part: &'a Part,
    pub kind: BuildingElementKind,
    pub transform: Affine3A,
}

impl BuildingElement<'_> {
    /// Part origin. For openings this is the center of the window or door.
    pub fn position(self) -> Vec3 {
        self.transform.transform_point3(Vec3::ZERO)
    }
}

impl Building {
    /// Direction outward from the main entrance facade.
    pub fn front_facade(&self) -> Facade {
        self.front
    }

    /// Position of the lowest door or gate. For an object without one, this
    /// returns the front edge of its nominal footprint at ground level.
    pub fn front_position(&self) -> Vec3 {
        self.elements()
            .filter(|e| {
                matches!(
                    e.kind,
                    BuildingElementKind::Door | BuildingElementKind::Gate
                )
            })
            .map(BuildingElement::position)
            .min_by(|a, b| a.z.total_cmp(&b.z))
            .unwrap_or(self.front.outward() * (self.front.outward().abs().dot(self.size) * 0.5))
    }

    /// Walk all generated parts in deterministic depth-first order.
    pub fn elements(&self) -> impl Iterator<Item = BuildingElement<'_>> {
        let mut stack = vec![(&self.root, Affine3A::IDENTITY)];
        std::iter::from_fn(move || {
            let (part, parent) = stack.pop()?;
            let transform = parent * part.transform.compute_affine();
            stack.extend(part.children.iter().rev().map(|child| (child, transform)));
            Some(BuildingElement {
                part,
                kind: kind(part.name),
                transform,
            })
        })
    }

    /// All facade, balcony, gable and roof windows in building-local coordinates.
    pub fn windows(&self) -> impl Iterator<Item = BuildingElement<'_>> {
        self.elements().filter(|element| element.kind.is_window())
    }
}

fn kind(name: &str) -> BuildingElementKind {
    use BuildingElementKind::*;
    match name {
        "окно" | "lantern-window" | "annex-upper-window" | "church-window" => Window,
        "gable-window" => GableWindow,
        "roof-window" => Skylight,
        "dormer-window" => DormerWindow,
        "балкон-стекло" => BalconyWindow,
        "дверь" | "radial-door" | "church-door" => Door,
        "ворота" => Gate,
        "балкон" => Balcony,
        "крыша" | "main-roof" | "wing-roof" | "radial-roof" | "pagoda-roof" | "church-arm-roof"
        | "church-hip-roof" | "church-apse-roof" | "church-porch-roof" => Roof,
        "entrance-canopy" => Canopy,
        "chimney" => Chimney,
        "парапет" | "radial-parapet" => Parapet,
        "column" | "pier" | "stilt" => Support,
        "roof-finial" | "roof-cross" => RoofFinial,
        _ => Other,
    }
}
