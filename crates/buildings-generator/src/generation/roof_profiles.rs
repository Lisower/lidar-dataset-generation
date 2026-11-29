use bevy::math::{Mat3, Quat, Vec3};
use bevy::transform::components::Transform;
use generation_core::geometry::Polygon;
use rand::RngExt;

use super::{BuildingColors, BuildingConfig, Part, RoofStyle};

pub(super) const MANSARD_INSET: f32 = 0.66;
pub(super) const MANSARD_BREAK_HEIGHT: f32 = 0.82;

pub(super) fn rectangular(style: RoofStyle, x: f32, y: f32, rise: f32) -> Vec<Polygon> {
    let mut faces = Vec::new();
    match style {
        RoofStyle::Gambrel => {
            let profile = [
                (-y, 0.0),
                (-y * 0.62, rise * 0.68),
                (0.0, rise),
                (y * 0.62, rise * 0.68),
                (y, 0.0),
            ];
            for pair in profile.windows(2) {
                let [(a, az), (b, bz)] = [pair[0], pair[1]];
                faces.push(
                    Polygon::quad(
                        Vec3::new(-x, a, az),
                        Vec3::new(x, a, az),
                        Vec3::new(x, b, bz),
                        Vec3::new(-x, b, bz),
                    )
                    .oriented(Vec3::Z),
                );
            }
            for sx in [-1.0, 1.0] {
                let points = profile
                    .iter()
                    .map(|&(y, z)| Vec3::new(x * sx, y, z))
                    .collect::<Vec<_>>();
                faces.push(Polygon::from_points(points).oriented(sx * Vec3::X));
            }
        }
        RoofStyle::Mansard => {
            let base = corners(x, y, 0.0);
            let bend = corners(
                x * MANSARD_INSET,
                y * MANSARD_INSET,
                rise * MANSARD_BREAK_HEIGHT,
            );
            let top = corners(x * 0.33, y * 0.33, rise);
            for i in 0..4 {
                let j = (i + 1) % 4;
                faces.push(Polygon::quad(base[i], base[j], bend[j], bend[i]).oriented(Vec3::Z));
                faces.push(Polygon::quad(bend[i], bend[j], top[j], top[i]).oriented(Vec3::Z));
            }
            faces.push(Polygon::from_points(top.to_vec()).oriented(Vec3::Z));
        }
        RoofStyle::Diamond | RoofStyle::CrossGable => {
            let base = corners(x, y, 0.0);
            let mid_height = if style == RoofStyle::Diamond {
                rise * 0.58
            } else {
                rise
            };
            let mid = [
                Vec3::new(0.0, -y, mid_height),
                Vec3::new(x, 0.0, mid_height),
                Vec3::new(0.0, y, mid_height),
                Vec3::new(-x, 0.0, mid_height),
            ];
            let center = Vec3::Z * rise;
            for i in 0..4 {
                let j = (i + 1) % 4;
                if style == RoofStyle::Diamond {
                    faces.push(Polygon::triangle(mid[i], mid[j], center).oriented(Vec3::Z));
                    faces.push(Polygon::triangle(mid[i], base[j], mid[j]).oriented(Vec3::Z));
                } else {
                    faces.push(Polygon::triangle(base[i], mid[i], center).oriented(Vec3::Z));
                    faces.push(Polygon::triangle(mid[i], base[j], center).oriented(Vec3::Z));
                }
                let outward = (mid[i] - Vec3::Z * mid_height).normalize();
                faces.push(Polygon::triangle(base[i], base[j], mid[i]).oriented(outward));
            }
        }
        _ => unreachable!("unsupported rectangular roof profile"),
    }
    faces
}

fn corners(x: f32, y: f32, z: f32) -> [Vec3; 4] {
    [
        Vec3::new(-x, -y, z),
        Vec3::new(x, -y, z),
        Vec3::new(x, y, z),
        Vec3::new(-x, y, z),
    ]
}

/// Fits a window in a convex vertical panel and cuts its aperture out of
/// the mesh before sampling points.
pub(super) fn gable_window(
    face: &Polygon,
    colors: &BuildingColors,
    config: &BuildingConfig,
) -> Option<(Vec<Polygon>, Part)> {
    let normal = face.normal();
    let along = Vec3::Z.cross(normal).normalize();
    let points = face.points();
    let center = points.iter().copied().sum::<Vec3>() / points.len() as f32;
    let inside = |p: Vec3| {
        points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .all(|(&a, &b)| (b - a).cross(p - a).dot(normal) >= -1e-4)
    };
    for scale in [1.0, 0.8, 0.6] {
        let width = config.window_width.min(1.5) * scale;
        let height = config.window_height.min(1.1) * scale;
        if width < 0.4 || height < 0.4 {
            continue;
        }
        let dx = width * 0.5 + 0.09;
        let dz = height * 0.5 + 0.09;
        if ![-1.0, 1.0].into_iter().all(|x| {
            [-1.0, 1.0]
                .into_iter()
                .all(|z| inside(center + along * (dx * x) + Vec3::Z * (dz * z)))
        }) {
            continue;
        }
        let wall = cut_opening(face, center, along, width, height);
        let window = opening(
            "gable-window",
            center,
            normal,
            width,
            height,
            colors.window,
            config,
        );
        return Some((wall, window));
    }
    None
}

/// Sample the gable-window probability once per building; individual gables
/// must still have enough clearance to hold an actual opening.
pub(super) fn has_gable_windows(config: &BuildingConfig) -> bool {
    config
        .seed
        .with_label("gable-windows")
        .rng()
        .random::<f32>()
        < config.gable_window_probability
}

pub(super) fn cut_opening(
    face: &Polygon,
    center: Vec3,
    along: Vec3,
    width: f32,
    height: f32,
) -> Vec<Polygon> {
    let mut wall = Vec::new();
    let mut remainder = Some(face.clone());
    for (axis, half) in [
        (along, width * 0.5),
        (-along, width * 0.5),
        (Vec3::Z, height * 0.5),
        (-Vec3::Z, height * 0.5),
    ] {
        let Some(panel) = remainder.take() else { break };
        let limit = axis.dot(center) + half;
        wall.extend(clip(&panel, -axis, -limit));
        remainder = clip(&panel, axis, limit);
    }
    wall
}

pub(super) fn clip(face: &Polygon, axis: Vec3, limit: f32) -> Option<Polygon> {
    let mut vertices = Vec::new();
    let pts = face.points();
    for (&a, &b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
        let da = a.dot(axis) - limit;
        let db = b.dot(axis) - limit;
        if da <= 0.0 {
            vertices.push(a);
        }
        if da * db < 0.0 {
            vertices.push(a.lerp(b, da / (da - db)));
        }
    }
    if vertices.len() < 3 {
        return None;
    }
    // Polygon normals and triangulation start at the first vertex.
    // Remove collinear vertices introduced when a cut meets an existing edge.
    let mut clean = Vec::new();
    for i in 0..vertices.len() {
        let p = vertices[i];
        let a = vertices[(i + vertices.len() - 1) % vertices.len()];
        let b = vertices[(i + 1) % vertices.len()];
        if (p - a).cross(b - p).length_squared() > 1e-12 {
            clean.push(p);
        }
    }
    (clean.len() >= 3).then(|| Polygon::from_points(clean))
}

/// Place a chimney where its entire footprint fits on a single roof plane.
pub(super) fn chimney(faces: &[Polygon], config: &BuildingConfig) -> Option<Part> {
    let corners = corners(0.21, 0.21, 0.0);
    let (center, normal) = faces
        .iter()
        .filter_map(|face| {
            let normal = face.normal();
            if normal.z < 0.15 {
                return None;
            }
            let pts = face.points();
            let center = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
            let fits = corners.iter().all(|c| {
                pts.iter().zip(pts.iter().cycle().skip(1)).all(|(&a, &b)| {
                    (b - a).truncate().perp_dot((center + *c - a).truncate()) > 1e-4
                })
            });
            fits.then_some((center, normal))
        })
        .max_by(|(a, _), (b, _)| a.z.total_cmp(&b.z))?;
    let base = corners.map(|p| p.with_z(-(normal.x * p.x + normal.y * p.y) / normal.z - 0.02));
    let top_z = base.iter().map(|p| p.z).fold(0.0, f32::max) + 1.0;
    let top = corners.map(|p| p.with_z(top_z));
    let mut panels = vec![Polygon::from_points(top.to_vec()).oriented(Vec3::Z)];
    for i in 0..4 {
        let next = (i + 1) % 4;
        panels.push(Polygon::quad(base[i], base[next], top[next], top[i]));
    }
    Some(Part::from_faces(
        "chimney",
        panels,
        super::palette::CHIMNEY,
        Transform::from_translation(center),
        false,
        config,
    ))
}

pub(super) fn opening(
    name: &'static str,
    center: Vec3,
    outward: Vec3,
    width: f32,
    height: f32,
    color: bevy::color::Color,
    config: &BuildingConfig,
) -> Part {
    let rotation = Quat::from_mat3(&Mat3::from_cols(Vec3::Z.cross(outward), Vec3::Z, outward));
    let mut group = Part::group(
        name,
        color,
        Transform::from_translation(center).with_rotation(rotation),
    );
    for sign in [-1.0, 1.0] {
        group = group.child(Part::boxed(
            "opening-frame",
            Vec3::new(width + 0.12, 0.06, 0.08),
            Vec3::Z,
            super::palette::FRAME,
            Transform::from_xyz(0.0, sign * (height * 0.5 + 0.03), 0.02),
            config,
        ));
        group = group.child(Part::boxed(
            "opening-frame",
            Vec3::new(0.06, height, 0.08),
            Vec3::Z,
            super::palette::FRAME,
            Transform::from_xyz(sign * (width * 0.5 + 0.03), 0.0, 0.02),
            config,
        ));
    }
    group.child(Part::boxed(
        "opening-fill",
        Vec3::new(width, height, 0.04),
        Vec3::Z,
        color,
        Transform::from_xyz(0.0, 0.0, -0.01),
        config,
    ))
}
