use bevy::color::Color;
use bevy::math::{Vec2, Vec3};
use bevy::transform::components::Transform;
use generation_core::geometry::Polygon;
use generation_core::occupancy::Occupancy;
use rand::RngExt;
use std::f32::consts::PI;

use super::{
    Building, BuildingColors, BuildingConfig, Part, RoofStyle, block, church_tower, finish,
};
use crate::generation::roof_profiles::clip;

#[allow(clippy::too_many_arguments)]
pub(super) fn generate(
    config: &BuildingConfig,
    mut colors: BuildingColors,
    roof: RoofStyle,
    sides: usize,
    radius: f32,
    height: f32,
    overhang: f32,
) -> Building {
    let mut rng = config.seed.with_label("church-layout").rng();
    let side_centers: &[Vec3] = if roof == RoofStyle::PyramidSpire {
        &[]
    } else {
        match rng.random_range(0..3) {
            0 => &[],
            1 => &[Vec3::X, Vec3::NEG_X],
            _ => &[Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y],
        }
    };
    let (wall, trim, slate, dome) = match rng.random_range(0..3) {
        0 => (
            Color::srgb(0.94, 0.89, 0.78),
            Color::srgb(0.99, 0.96, 0.88),
            Color::srgb(0.26, 0.35, 0.29),
            Color::srgb(0.80, 0.56, 0.24),
        ),
        1 => (
            Color::srgb(0.88, 0.86, 0.81),
            Color::srgb(0.97, 0.96, 0.91),
            Color::srgb(0.22, 0.28, 0.32),
            Color::srgb(0.23, 0.41, 0.61),
        ),
        _ => (
            Color::srgb(0.62, 0.34, 0.27),
            Color::srgb(0.89, 0.81, 0.66),
            Color::srgb(0.27, 0.32, 0.31),
            Color::srgb(0.80, 0.59, 0.28),
        ),
    };
    colors.wall = wall;
    colors.roof = dome;
    colors.window = Color::srgb(0.14, 0.24, 0.29);
    colors.door = Color::srgb(0.28, 0.17, 0.12);

    let r = radius * if side_centers.is_empty() { 1.0 } else { 1.14 };
    let (arm, core, end) = (r * 0.29, r * 0.44, r * 0.91);
    let rise = r * 0.18;
    let plan = footprint(arm, core, end);
    let mut root = Part::group("special-building", wall, Transform::IDENTITY);
    let mut wall_faces = Vec::new();
    for (i, (&a, &b)) in plan.iter().zip(plan.iter().cycle().skip(1)).enumerate() {
        let normal = (b - a).cross(Vec3::Z).normalize();
        let axis = (b - a).normalize();
        let width = a.distance(b);
        let panel = vertical_panel(a, b, 0.0, height);
        let front = i == 0;
        let rear = a.y == end && b.y == end;
        if rear || width < r * 0.36 {
            wall_faces.push(panel);
        } else {
            let (opening_width, opening_height, elevation, fill, name) = if front {
                (
                    r * 0.25,
                    height * 0.48,
                    height * 0.24 + 0.015,
                    colors.door,
                    "church-door",
                )
            } else {
                (
                    r * 0.13,
                    height * 0.40,
                    height * 0.56,
                    colors.window,
                    "church-window",
                )
            };
            let center = (a + b) * 0.5 + Vec3::Z * elevation;
            let outline = arch(center, axis, opening_width, opening_height);
            wall_faces.extend(cut_arch(panel, &outline, normal));
            root = root.child(arch_part(
                name,
                center,
                axis,
                normal,
                opening_width,
                opening_height,
                fill,
                trim,
                config,
            ));
        }
    }
    root = root.child(faces("church-walls", wall_faces, wall, config));
    for outward in [Vec3::NEG_Y, Vec3::X, Vec3::Y, Vec3::NEG_X] {
        let along = Vec3::Z.cross(outward);
        let a = outward * (end + overhang * 0.5) - along * (arm + overhang * 0.45);
        let b = outward * (end + overhang * 0.5) + along * (arm + overhang * 0.45);
        root = root.child(gable(
            "church-arm-roof",
            a,
            b,
            outward,
            end - core + overhang * 0.5,
            height,
            rise,
            slate,
            trim,
            config,
        ));
        for sign in [-1.0, 1.0] {
            let pos = outward * (end - r * 0.018) + along * (arm * 0.87 * sign);
            let width = r * 0.047;
            let size = Vec3::new(width, width, height);
            root = root.child(block(
                "church-pilaster",
                size,
                pos + Vec3::Z * (height * 0.5),
                trim,
                config,
            ));
            root = root.child(block(
                "church-pilaster-cap",
                Vec3::new(width * 1.5, width * 1.5, r * 0.047),
                pos + Vec3::Z * (height - r * 0.023),
                trim,
                config,
            ));
        }
    }
    let tier_top = height + r * 0.29;
    let crown = tier_top + r * 0.13;
    let main_radius = r * 0.27;
    // The upper square rises above the four gables and tapers to the drum.
    let mut tier = Vec::new();
    let square = |half: f32, z| {
        [
            Vec3::new(-half, -half, z),
            Vec3::new(half, -half, z),
            Vec3::new(half, half, z),
            Vec3::new(-half, half, z),
        ]
    };
    let base = square(core, height);
    let ledge = square(core, tier_top);
    let top = square(r * 0.285, crown);
    let mut upper_roof = vec![Polygon::from_points(top.to_vec()).oriented(Vec3::Z)];
    for i in 0..4 {
        let j = (i + 1) % 4;
        tier.push(Polygon::quad(base[i], base[j], ledge[j], ledge[i]));
        upper_roof.push(Polygon::quad(ledge[i], ledge[j], top[j], top[i]).oriented(Vec3::Z));
    }
    root = root
        .child(faces("church-upper-tier", tier, wall, config))
        .child(faces("church-hip-roof", upper_roof, slate, config))
        .child(church_tower(
            Vec3::Z * crown,
            roof,
            sides,
            main_radius,
            r * 0.26,
            r * 0.025,
            &colors,
            config,
        ));
    for &direction in side_centers {
        root = root.child(church_tower(
            direction * (r * 0.70) + Vec3::Z * (height + rise * 0.42),
            roof,
            sides,
            r * 0.135,
            r * 0.22,
            r * 0.014,
            &colors,
            config,
        ));
    }
    root = root
        .child(apse(end, r, height * 0.61, wall, slate, trim, config))
        .child(porch(end, r, height, slate, trim, config));

    finish(
        config,
        colors,
        root,
        roof,
        Vec3::new(end * 2.0, end * 2.0 + r * 0.54, crown + r * 0.26),
        Occupancy::circle(Vec2::ZERO, end + r * 0.35 + overhang + 0.2),
        1,
        overhang,
        false,
        true,
    )
}

fn footprint(arm: f32, core: f32, end: f32) -> [Vec3; 20] {
    [
        (-arm, -end),
        (arm, -end),
        (arm, -core),
        (core, -core),
        (core, -arm),
        (end, -arm),
        (end, arm),
        (core, arm),
        (core, core),
        (arm, core),
        (arm, end),
        (-arm, end),
        (-arm, core),
        (-core, core),
        (-core, arm),
        (-end, arm),
        (-end, -arm),
        (-core, -arm),
        (-core, -core),
        (-arm, -core),
    ]
    .map(|(x, y)| Vec3::new(x, y, 0.0))
}

fn faces(name: &'static str, faces: Vec<Polygon>, color: Color, config: &BuildingConfig) -> Part {
    Part::from_faces(name, faces, color, Transform::IDENTITY, false, config)
}

fn vertical_panel(a: Vec3, b: Vec3, base: f32, top: f32) -> Polygon {
    Polygon::quad(a.with_z(base), b.with_z(base), b.with_z(top), a.with_z(top))
}

fn arch(center: Vec3, axis: Vec3, width: f32, height: f32) -> Vec<Vec3> {
    let half = width * 0.5;
    let bottom = center - Vec3::Z * (height * 0.5);
    let mut vertices = vec![bottom - axis * half, bottom + axis * half];
    let spring = center + Vec3::Z * (height * 0.5 - half);
    vertices.extend((0..=8).map(|i| {
        let angle = PI * i as f32 / 8.0;
        spring + axis * (half * angle.cos()) + Vec3::Z * (half * angle.sin())
    }));
    vertices
}

fn cut_arch(panel: Polygon, outline: &[Vec3], outward: Vec3) -> Vec<Polygon> {
    let mut walls = Vec::new();
    let mut inside = Some(panel);
    for (&a, &b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let Some(face) = inside.take() else { break };
        let normal = (b - a).normalize().cross(outward);
        let limit = normal.dot(a);
        walls.extend(clip(&face, -normal, -limit));
        inside = clip(&face, normal, limit);
    }
    walls
}

#[allow(clippy::too_many_arguments)]
fn arch_part(
    name: &'static str,
    center: Vec3,
    axis: Vec3,
    outward: Vec3,
    w: f32,
    h: f32,
    fill: Color,
    trim: Color,
    config: &BuildingConfig,
) -> Part {
    let inner = arch(Vec3::ZERO, axis, w, h);
    let border = w * 0.12;
    let outer = arch(outward * 0.045, axis, w + border * 2.0, h + border * 2.0);
    let inner_edge: Vec<_> = inner.iter().map(|p| *p + outward * 0.045).collect();
    let mut frame = Vec::new();
    for i in 0..inner.len() {
        let j = (i + 1) % inner.len();
        frame.push(
            Polygon::quad(outer[i], outer[j], inner_edge[j], inner_edge[i]).oriented(outward),
        );
    }
    Part::group(name, fill, Transform::from_translation(center))
        .child(faces(
            "arch-fill",
            vec![Polygon::from_points(inner).oriented(outward)],
            fill,
            config,
        ))
        .child(faces("arch-frame", frame, trim, config))
}

#[allow(clippy::too_many_arguments)]
fn gable(
    name: &'static str,
    a: Vec3,
    b: Vec3,
    outward: Vec3,
    depth: f32,
    z: f32,
    rise: f32,
    slate: Color,
    trim: Color,
    config: &BuildingConfig,
) -> Part {
    let a = a.with_z(z);
    let b = b.with_z(z);
    let apex = (a + b) * 0.5 + Vec3::Z * rise;
    let back = -outward * depth;
    let slope = |edge| Polygon::quad(edge, apex, apex + back, edge + back).oriented(Vec3::Z);
    Part::group(name, slate, Transform::IDENTITY)
        .child(faces(
            "church-pediment",
            vec![Polygon::triangle(a, b, apex).oriented(outward)],
            trim,
            config,
        ))
        .child(faces(
            "church-slopes",
            vec![slope(a), slope(b)],
            slate,
            config,
        ))
}

fn apse(
    end: f32,
    r: f32,
    height: f32,
    wall: Color,
    slate: Color,
    trim: Color,
    config: &BuildingConfig,
) -> Part {
    let ring: Vec<_> = (0..=12)
        .map(|i| {
            let angle = PI * i as f32 / 12.0;
            Vec3::new(r * 0.27 * angle.cos(), end + r * 0.23 * angle.sin(), 0.0)
        })
        .collect();
    let mut walls = Vec::new();
    let mut roof = Vec::new();
    let mut group = Part::group("church-apse", wall, Transform::IDENTITY);
    let cap = Vec3::new(0.0, end, height + r * 0.23);
    for (i, edge) in ring.windows(2).enumerate() {
        let (a, b) = (edge[0], edge[1]);
        let panel = vertical_panel(a, b, 0.0, height);
        if matches!(i, 2 | 5 | 9) {
            let normal = panel.normal();
            let axis = (b - a).normalize();
            let center = (a + b) * 0.5 + Vec3::Z * (height * 0.57);
            let width = a.distance(b) * 0.52;
            let h = height * 0.41;
            walls.extend(cut_arch(panel, &arch(center, axis, width, h), normal));
            group = group.child(arch_part(
                "church-window",
                center,
                axis,
                normal,
                width,
                h,
                Color::srgb(0.14, 0.24, 0.29),
                trim,
                config,
            ));
        } else {
            walls.push(panel);
        }
        roof.push(Polygon::triangle(a.with_z(height), b.with_z(height), cap).oriented(Vec3::Z));
    }
    group
        .child(faces("apse-walls", walls, wall, config))
        .child(faces("church-apse-roof", roof, slate, config))
}

fn porch(
    end: f32,
    r: f32,
    height: f32,
    slate: Color,
    trim: Color,
    config: &BuildingConfig,
) -> Part {
    let depth = r * 0.19;
    let front = end + depth;
    let eave = height * 0.56;
    let mut portico = gable(
        "church-porch-roof",
        Vec3::new(-r * 0.23, -front, 0.0),
        Vec3::new(r * 0.23, -front, 0.0),
        Vec3::NEG_Y,
        depth,
        eave,
        r * 0.14,
        slate,
        trim,
        config,
    );
    for sign in [-1.0, 1.0] {
        let x = sign * r * 0.185;
        portico = portico.child(block(
            "column",
            Vec3::new(r * 0.055, r * 0.06, eave),
            Vec3::new(x, -front + r * 0.026, eave * 0.5),
            trim,
            config,
        ));
    }
    for (width, offset, top) in [(0.52, 0.05, 0.12), (0.48, 0.0, 0.24)] {
        portico = portico.child(block(
            "church-step",
            Vec3::new(r * width, depth + r * (0.10 + offset), top),
            Vec3::new(0.0, -(end + depth * 0.5 + r * offset), top * 0.5),
            trim,
            config,
        ));
    }
    portico
}
