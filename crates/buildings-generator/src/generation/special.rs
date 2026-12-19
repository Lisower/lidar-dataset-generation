//! Radial buildings and other footprints with custom construction.
use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::color::Color;
use bevy::math::{Vec2, Vec3};
use bevy::transform::components::Transform;
use generation_core::geometry::{Polygon, box_polygons};
use generation_core::occupancy::Occupancy;
use rand::RngExt;

use super::palette::{DOORS, ROOFS, WALLS, WINDOWS, pick};
use super::roof_profiles::{cut_opening, opening};
use super::{Building, BuildingColors, BuildingConfig, BuildingPreset, Facade, Part, RoofStyle};

mod church;

pub(super) fn generate(config: &BuildingConfig) -> Building {
    use BuildingPreset::*;
    if config.preset == Bungalow {
        return bungalow(config);
    }
    let mut rng = config.seed.with_label("special-building").rng();
    let styles = config.preset.roof_styles();
    let roof = styles[rng.random_range(0..styles.len())];
    let mut colors = BuildingColors {
        wall: pick(&mut rng, &WALLS),
        roof: pick(&mut rng, &ROOFS),
        window: pick(&mut rng, &WINDOWS),
        door: pick(&mut rng, &DOORS),
        railing: pick(&mut rng, &DOORS),
    };
    let (radius, height) = match config.preset {
        Silo => (rng.random_range(2.3..4.0), rng.random_range(7.0..15.0)),
        WaterTower => (rng.random_range(2.6..4.2), rng.random_range(11.0..21.0)),
        StorageTank => (rng.random_range(3.5..6.0), rng.random_range(3.0..6.5)),
        Cistern => (rng.random_range(1.1..1.7), rng.random_range(4.8..7.5)),
        Rotunda => (rng.random_range(3.0..5.2), rng.random_range(3.3..4.8)),
        Well => (rng.random_range(1.1..1.6), rng.random_range(2.5..3.2)),
        Tower => (rng.random_range(2.5..4.8), rng.random_range(9.5..17.0)),
        Lighthouse => (rng.random_range(2.4..3.6), rng.random_range(12.0..24.0)),
        Church => (rng.random_range(4.0..6.8), rng.random_range(5.0..8.0)),
        Pagoda => (rng.random_range(4.0..6.0), rng.random_range(2.4..3.2)),
        _ => unreachable!(),
    };
    let sides = match (config.preset, roof) {
        (Pagoda, _) => {
            if rng.random() {
                4
            } else {
                8
            }
        }
        (_, RoofStyle::Pyramid | RoofStyle::PyramidSpire) => {
            if rng.random() {
                4
            } else {
                8
            }
        }
        (Tower, RoofStyle::Flat) => [6, 8, 24][rng.random_range(0..3)],
        _ => 24,
    };
    let overhang = match config.preset {
        Pagoda => radius * 0.24,
        Well | Rotunda => radius * 0.18,
        _ => radius * 0.07,
    };
    let mut root = Part::group("special-building", colors.wall, Transform::IDENTITY);
    let mut roof_base = height;
    let mut roof_radius = radius;
    let mut floors = 1;
    let mut has_door = false;

    match config.preset {
        Silo => {
            colors.wall = Color::srgb(0.65, 0.69, 0.70);
            root = root.child(shell(
                "silo",
                sides,
                &[(radius, 0.0), (radius, height)],
                colors.wall,
                config,
            ));
            root = root.child(block(
                "silo-hatch",
                Vec3::new(0.7, 0.12, 0.8),
                Vec3::new(0.0, -apothem(radius, sides), 1.0),
                colors.door,
                config,
            ));
        }
        StorageTank => {
            colors.wall = Color::srgb(0.74, 0.77, 0.78);
            root = root.child(shell(
                "tank",
                sides,
                &[(radius, 0.0), (radius, height)],
                colors.wall,
                config,
            ));
            for z in [0.24, height * 0.52, height - 0.24] {
                let r = radius + 0.085;
                root = root.child(shell(
                    "tank-band",
                    sides,
                    &[
                        (radius, z - 0.08),
                        (r, z - 0.08),
                        (r, z + 0.08),
                        (radius, z + 0.08),
                    ],
                    colors.roof,
                    config,
                ));
            }
        }
        Cistern => {
            colors.wall = Color::srgb(0.48, 0.57, 0.59);
            let z = radius + 0.45;
            let length = height;
            let half = length * 0.5;
            let profile = if roof == RoofStyle::Dome {
                let end = radius * 0.55;
                let mut profile: Vec<_> = [0.0_f32, 0.2, 0.42, 0.72, 1.0]
                    .into_iter()
                    .map(|t| (radius * (1.0 - (1.0 - t).powi(2)).sqrt(), -half + end * t))
                    .collect();
                let other: Vec<_> = profile.iter().rev().map(|&(r, y)| (r, -y)).collect();
                profile.extend(other);
                profile
            } else {
                vec![(radius, -half), (radius, half)]
            };
            let mut tank = closed_shell("horizontal-cistern", sides, &profile, colors.wall, config);
            tank.transform = Transform::from_xyz(0.0, 0.0, z)
                .with_rotation(bevy::math::Quat::from_rotation_x(FRAC_PI_2));
            root = root.child(tank);
            for y in [-length * 0.27, length * 0.27] {
                root = root.child(block(
                    "cistern-saddle",
                    Vec3::new(radius * 1.52, 0.42, 0.85),
                    Vec3::new(0.0, y, 0.425),
                    colors.roof,
                    config,
                ));
            }
            root = root.child(block(
                "tank-hatch",
                Vec3::new(0.6, 0.6, 0.18),
                Vec3::new(0.0, 0.0, z + radius),
                colors.roof,
                config,
            ));
            return finish(
                config,
                colors,
                root,
                roof,
                Vec3::new(radius * 2.0, length, z + radius),
                Occupancy::square(
                    Vec2::ZERO,
                    Vec2::new(radius, length * 0.5) + Vec2::splat(0.2),
                    0.0,
                ),
                1,
                0.0,
                false,
                false,
            );
        }
        WaterTower => {
            let z = height * 0.72;
            root = root.child(shell(
                "tower-shaft",
                sides,
                &[(radius * 0.4, 0.0), (radius * 0.32, z)],
                colors.wall,
                config,
            ));
            root = root.child(shell(
                "water-tank",
                sides,
                &[
                    (radius * 0.32, z),
                    (radius, z + (height - z) * 0.24),
                    (radius, height),
                ],
                colors.wall,
                config,
            ));
        }
        Rotunda => {
            root = root.child(closed_shell(
                "rotunda-base",
                sides,
                &[(radius, 0.0), (radius, 0.3)],
                colors.wall,
                config,
            ));
            root = root.children(columns(
                10,
                radius * 0.82,
                radius * 0.085,
                0.3,
                height,
                "column",
                colors.wall,
                config,
            ));
        }
        Well => {
            let outer = radius * 0.73;
            let inner = outer * 0.72;
            root = root.child(shell(
                "well-ring",
                24,
                &[(outer, 0.0), (outer, 0.95), (inner, 0.95), (inner, 0.12)],
                colors.wall,
                config,
            ));
            root = root.child(closed_shell(
                "well-water",
                24,
                &[(inner, 0.19), (inner, 0.22)],
                Color::srgb(0.19, 0.39, 0.46),
                config,
            ));
            for x in [-radius * 0.73, radius * 0.73] {
                root = root.child(block(
                    "pier",
                    Vec3::new(0.18, 0.18, height),
                    Vec3::new(x, 0.0, height * 0.5),
                    colors.door,
                    config,
                ));
            }
        }
        Tower => {
            has_door = true;
            floors = 3;
            root = root.child(body(sides, radius, height, floors, &colors, config));
        }
        Lighthouse => {
            has_door = true;
            colors.wall = Color::srgb(0.86, 0.84, 0.76);
            let stripe = Color::srgb(0.63, 0.19, 0.16);
            let r = |z: f32| radius * (1.0 - 0.31 * (z / height - 0.2).max(0.0) / 0.8);
            root = root.child(body(sides, radius, height / 5.0, 1, &colors, config));
            for i in 1..5 {
                let a = height * i as f32 / 5.0;
                let b = height * (i + 1) as f32 / 5.0;
                root = root.child(shell(
                    "lighthouse-band",
                    sides,
                    &[(r(a), a), (r(b), b)],
                    if i % 2 == 0 { colors.wall } else { stripe },
                    config,
                ));
            }
            root = root.child(closed_shell(
                "lighthouse-gallery",
                sides,
                &[(radius * 0.86, height - 0.19), (radius * 0.86, height)],
                colors.roof,
                config,
            ));
            roof_radius = radius * 0.56;
            roof_base += 1.55;
            let lantern = ring(sides, roof_radius, height);
            let light = Color::srgb(0.53, 0.73, 0.84);
            for i in 0..sides {
                let a = lantern[i];
                let b = lantern[(i + 1) % sides];
                let center = (a + b) * 0.5 + Vec3::Z * 0.775;
                root = root.child(opening(
                    "lantern-window",
                    center,
                    center.with_z(0.0).normalize(),
                    (a.distance(b) - 0.10).max(0.13),
                    1.42,
                    light,
                    config,
                ));
            }
        }
        Church => {
            return church::generate(config, colors, roof, sides, radius, height, overhang);
        }
        Pagoda => {
            has_door = true;
            floors = rng.random_range(3..=5);
            for i in 0..floors {
                let r = radius * 0.79_f32.powi(i as i32);
                let base = height * i as f32;
                let wall_height = height - 0.14;
                let mut tier = if i == 0 {
                    body(sides, r, wall_height, 1, &colors, config)
                } else {
                    shell(
                        "pagoda-tier",
                        sides,
                        &[(r, 0.0), (r, wall_height)],
                        colors.wall,
                        config,
                    )
                };
                tier.transform.translation.z = base;
                root = root.child(tier);
                let top = base + height;
                let edge = r * 1.24;
                let mut profile = vec![
                    (r, top - 0.23),
                    (edge, top - 0.23),
                    (edge, top - 0.08),
                    (r * 1.12, top - 0.24),
                    (r * 0.95, top - 0.10),
                ];
                if i + 1 == floors {
                    profile.push((0.0, top));
                } else {
                    profile.push((r * 0.79, top));
                }
                root = root.child(shell("pagoda-roof", sides, &profile, colors.roof, config));
            }
            roof_base *= floors as f32;
            root = root.child(finial(radius * 0.12, roof_base, false, colors.roof, config));
        }
        _ => unreachable!(),
    }

    let parapet = roof == RoofStyle::Flat
        && config.preset != Cistern
        && config.parapet_height > 0.0
        && rng.random::<f32>() < config.parapet_probability;
    if config.preset != Pagoda {
        let eave = roof_radius + overhang;
        let rise = radial_rise(roof, roof_radius, config);
        root = root.child(radial_roof(
            roof,
            sides,
            roof_radius,
            eave,
            roof_base,
            rise,
            colors.roof,
            config,
        ));
        if parapet {
            root = root.child(shell(
                "radial-parapet",
                sides,
                &[
                    (eave, roof_base + rise),
                    (eave, roof_base + rise + config.parapet_height),
                    (eave - 0.15, roof_base + rise + config.parapet_height),
                    (eave - 0.15, roof_base + rise),
                ],
                colors.roof,
                config,
            ));
        }
        if matches!(config.preset, Tower | Rotunda) && roof.is_pitched() && rng.random() {
            root = root.child(finial(
                roof_radius * 0.20,
                roof_base + rise,
                false,
                colors.roof,
                config,
            ));
        }
    }
    finish(
        config,
        colors,
        root,
        roof,
        Vec3::new(radius * 2.0, radius * 2.0, roof_base),
        Occupancy::circle(Vec2::ZERO, radius + radius * 0.25 + 0.2),
        floors,
        overhang,
        parapet,
        has_door,
    )
}

#[allow(clippy::too_many_arguments)]
fn church_tower(
    origin: Vec3,
    roof: RoofStyle,
    sides: usize,
    radius: f32,
    drum_height: f32,
    overhang: f32,
    colors: &BuildingColors,
    config: &BuildingConfig,
) -> Part {
    let rise = if roof == RoofStyle::Dome {
        radius * 0.82
    } else {
        radial_rise(roof, radius, config)
    };
    Part::group(
        "church-tower",
        colors.wall,
        Transform::from_translation(origin),
    )
    .child(shell(
        "roof-drum",
        sides,
        &[(radius, 0.0), (radius, drum_height)],
        colors.wall,
        config,
    ))
    .child(radial_roof(
        roof,
        sides,
        radius,
        radius + overhang,
        drum_height,
        rise,
        colors.roof,
        config,
    ))
    .child(finial(
        radius * 0.2,
        drum_height + rise,
        true,
        colors.roof,
        config,
    ))
}

fn radial_rise(roof: RoofStyle, radius: f32, config: &BuildingConfig) -> f32 {
    match roof {
        RoofStyle::Flat => config.roof_thickness,
        RoofStyle::ConeSpire | RoofStyle::PyramidSpire => radius * 2.0,
        RoofStyle::Onion | RoofStyle::Bell => radius * 0.95,
        _ => radius * 0.55,
    }
}

#[allow(clippy::too_many_arguments)]
fn finish(
    config: &BuildingConfig,
    colors: BuildingColors,
    root: Part,
    roof: RoofStyle,
    size: Vec3,
    occupancy: Occupancy,
    floors: u32,
    overhang: f32,
    parapet: bool,
    has_door: bool,
) -> Building {
    let point_cloud = root.collect_cloud();
    Building {
        config: config.clone(),
        seed: config.seed,
        size,
        floors,
        floor_height: size.z / floors as f32,
        entrance_count: u32::from(has_door),
        front: Facade::South,
        roof,
        roof_pitch_deg: 0.0,
        overhang,
        parapet,
        dormer: false,
        over_water: false,
        colors,
        root,
        occupancy,
        point_cloud,
    }
}

fn bungalow(config: &BuildingConfig) -> Building {
    let mut cfg = config.clone();
    cfg.min_floors = 1;
    cfg.max_floors = 1;
    cfg.dormer_probability = 0.0;
    cfg.chimney_probability = 0.0;
    let mut building = Building::generate_rectangular(&cfg);
    let mut rng = config.seed.with_label("bungalow-stilts").rng();
    if rng.random() {
        let elevation = rng.random_range(1.2..2.1);
        let mut raised = Part::group(
            "raised-bungalow",
            building.colors.wall,
            Transform::from_xyz(0.0, 0.0, elevation),
        );
        raised.children = std::mem::take(&mut building.root.children);
        building.root = building.root.child(raised);
        let l = building.size.x;
        let w = building.size.y;
        for x in [-l * 0.42, 0.0, l * 0.42] {
            for y in [-w * 0.42, w * 0.42] {
                building.root = building.root.child(block(
                    "stilt",
                    Vec3::new(0.27, 0.27, elevation),
                    Vec3::new(x, y, elevation * 0.5),
                    building.colors.door,
                    &cfg,
                ));
            }
        }
        building.root = building.root.child(block(
            "bungalow-deck",
            Vec3::new(l + 0.24, w + 0.24, 0.16),
            Vec3::new(0.0, 0.0, elevation - 0.08),
            building.colors.door,
            &cfg,
        ));
        building.point_cloud = building.root.collect_cloud();
        building.size.z += elevation;
        building.over_water = true;
    }
    building
}

fn apothem(r: f32, sides: usize) -> f32 {
    r * (TAU * 0.5 / sides as f32).cos()
}

fn ring(sides: usize, radius: f32, z: f32) -> Vec<Vec3> {
    (0..sides)
        .map(|i| {
            let angle = -FRAC_PI_2 + TAU * (i as f32 - 0.5) / sides as f32;
            Vec3::new(radius * angle.cos(), radius * angle.sin(), z)
        })
        .collect()
}

fn strip(sides: usize, profile: &[(f32, f32)]) -> Vec<Polygon> {
    let rings: Vec<_> = profile.iter().map(|&(r, z)| ring(sides, r, z)).collect();
    let mut faces = Vec::new();
    for pair in rings.windows(2) {
        for i in 0..sides {
            let j = (i + 1) % sides;
            let (a, b, c, d) = (pair[0][i], pair[0][j], pair[1][j], pair[1][i]);
            if a.distance_squared(d) < 1e-8 && b.distance_squared(c) < 1e-8 {
                continue;
            }
            if a.distance_squared(b) < 1e-8 {
                faces.push(Polygon::triangle(a, c, d));
            } else if c.distance_squared(d) < 1e-8 {
                faces.push(Polygon::triangle(a, b, c));
            } else {
                faces.push(Polygon::quad(a, b, c, d));
            }
        }
    }
    faces
}

fn shell(
    name: &'static str,
    sides: usize,
    profile: &[(f32, f32)],
    color: Color,
    config: &BuildingConfig,
) -> Part {
    Part::from_faces(
        name,
        strip(sides, profile),
        color,
        Transform::IDENTITY,
        false,
        config,
    )
}

fn closed_shell(
    name: &'static str,
    sides: usize,
    profile: &[(f32, f32)],
    color: Color,
    config: &BuildingConfig,
) -> Part {
    let mut faces = strip(sides, profile);
    let (r, z) = profile[0];
    if r > 0.0 {
        faces.push(Polygon::from_points(ring(sides, r, z)).oriented(-Vec3::Z));
    }
    let (r, z) = profile[profile.len() - 1];
    if r > 0.0 {
        faces.push(Polygon::from_points(ring(sides, r, z)).oriented(Vec3::Z));
    }
    Part::from_faces(name, faces, color, Transform::IDENTITY, false, config)
}

fn block(
    name: &'static str,
    size: Vec3,
    position: Vec3,
    color: Color,
    config: &BuildingConfig,
) -> Part {
    Part::from_faces(
        name,
        box_polygons(size),
        color,
        Transform::from_translation(position),
        false,
        config,
    )
}

fn body(
    sides: usize,
    r: f32,
    height: f32,
    floors: u32,
    colors: &BuildingColors,
    config: &BuildingConfig,
) -> Part {
    let mut group = Part::group("radial-body", colors.wall, Transform::IDENTITY);
    let mut walls = Vec::new();
    for (i, panel) in strip(sides, &[(r, 0.0), (r, height)])
        .into_iter()
        .enumerate()
    {
        let outward = panel.normal();
        let along = Vec3::Z.cross(outward);
        let edge = panel.points()[0].distance(panel.points()[1]);
        let center = (panel.points()[0] + panel.points()[1]) * 0.5;
        let mut panels = vec![panel];
        for floor in 0..floors {
            let door = i == 0 && floor == 0;
            let perimeter_windows = i % (sides / 4).max(1) == 0;
            if !door && !perimeter_windows {
                continue;
            }
            let w = (if door { 1.15 } else { 0.95_f32 }).min(edge * 0.70);
            let h = if door { 2.15 } else { 1.25 };
            let z = if door {
                h * 0.5 + 0.02
            } else {
                height / floors as f32 * (floor as f32 + 0.56)
            };
            let p = center + Vec3::Z * z;
            panels = panels
                .into_iter()
                .flat_map(|face| cut_opening(&face, p, along, w, h))
                .collect();
            group = group.child(opening(
                if door { "radial-door" } else { "окно" },
                p,
                outward,
                w,
                h,
                if door { colors.door } else { colors.window },
                config,
            ));
        }
        walls.extend(panels);
    }
    group.child(Part::from_faces(
        "radial-walls",
        walls,
        colors.wall,
        Transform::IDENTITY,
        false,
        config,
    ))
}

#[allow(clippy::too_many_arguments)]
fn columns(
    count: usize,
    ring_radius: f32,
    radius: f32,
    base: f32,
    height: f32,
    name: &'static str,
    color: Color,
    config: &BuildingConfig,
) -> Vec<Part> {
    ring(count, ring_radius, 0.0)
        .into_iter()
        .map(|position| {
            let mut column = shell(
                name,
                12,
                &[
                    (radius * 1.25, base),
                    (radius * 1.25, base + 0.14),
                    (radius, base + 0.23),
                    (radius, height - 0.22),
                    (radius * 1.3, height - 0.12),
                    (radius * 1.3, height),
                ],
                color,
                config,
            );
            column.transform.translation = position;
            column
        })
        .collect()
}

fn profile(style: RoofStyle) -> &'static [(f32, f32)] {
    match style {
        RoofStyle::Flat => &[(1.0, 1.0), (0.0, 1.0)],
        RoofStyle::Cone | RoofStyle::Pyramid | RoofStyle::ConeSpire | RoofStyle::PyramidSpire => {
            &[(0.0, 1.0)]
        }
        RoofStyle::Dome => &[
            (0.98, 0.23),
            (0.9, 0.48),
            (0.73, 0.72),
            (0.51, 0.87),
            (0.27, 0.96),
            (0.0, 1.0),
        ],
        RoofStyle::Bell => &[
            (0.76, 0.12),
            (0.60, 0.30),
            (0.55, 0.56),
            (0.44, 0.78),
            (0.24, 0.95),
            (0.0, 1.0),
        ],
        RoofStyle::Onion => &[
            (1.13, 0.22),
            (1.08, 0.43),
            (0.84, 0.62),
            (0.53, 0.78),
            (0.25, 0.89),
            (0.0, 1.0),
        ],
        RoofStyle::Pagoda => &[
            (0.95, 0.06),
            (0.78, 0.02),
            (0.57, 0.21),
            (0.36, 0.55),
            (0.0, 1.0),
        ],
        _ => unreachable!("unsupported radial roof"),
    }
}

fn radial_faces(
    style: RoofStyle,
    sides: usize,
    inner: f32,
    outer: f32,
    base: f32,
    rise: f32,
    thickness: f32,
) -> Vec<Polygon> {
    let mut rings = vec![
        (inner, base),
        (outer, base),
        (outer, base + thickness.min(rise * 0.4)),
    ];
    rings.extend(
        profile(style)
            .iter()
            .map(|&(r, t)| (r * outer, base + rise * t)),
    );
    let mut faces = strip(sides, &rings);
    // Seal the underside where a roof covers columns or a freestanding well.
    faces.push(Polygon::from_points(ring(sides, inner, base)).oriented(-Vec3::Z));
    faces
}

#[allow(clippy::too_many_arguments)]
fn radial_roof(
    style: RoofStyle,
    sides: usize,
    r: f32,
    outer: f32,
    base: f32,
    rise: f32,
    color: Color,
    config: &BuildingConfig,
) -> Part {
    Part::from_faces(
        "radial-roof",
        radial_faces(style, sides, r, outer, base, rise, config.roof_thickness),
        color,
        Transform::IDENTITY,
        false,
        config,
    )
}

pub(super) fn roof_faces(
    style: RoofStyle,
    length: f32,
    width: f32,
    overhang: f32,
    pitch: f32,
    config: &BuildingConfig,
) -> Vec<Polygon> {
    let radius = length.min(width) * 0.5;
    let sides = if matches!(
        style,
        RoofStyle::Pyramid | RoofStyle::PyramidSpire | RoofStyle::Pagoda
    ) {
        4
    } else {
        24
    };
    let rise = pitch.to_radians().tan().max(0.1) * radius;
    radial_faces(
        style,
        sides,
        radius,
        radius + overhang,
        0.0,
        rise,
        config.roof_thickness,
    )
}

fn finial(size: f32, base: f32, cross: bool, color: Color, config: &BuildingConfig) -> Part {
    let mut top = block(
        if cross { "roof-cross" } else { "roof-finial" },
        Vec3::new(size * 0.16, size * 0.16, size * 1.65),
        Vec3::new(0.0, 0.0, base + size * 0.82),
        color,
        config,
    );
    if cross {
        top = top.child(block(
            "cross-arm",
            Vec3::new(size, size * 0.16, size * 0.16),
            Vec3::new(0.0, 0.0, size * 0.23),
            color,
            config,
        ));
    } else {
        top = top.child(closed_shell(
            "finial-orb",
            12,
            &[
                (size * 0.12, size * 0.54),
                (size * 0.28, size * 0.66),
                (size * 0.12, size * 0.78),
            ],
            color,
            config,
        ));
    }
    top
}
