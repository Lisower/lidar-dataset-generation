//! Здание: данные, генерация и сборка облака точек.

use bevy::color::Color;
use bevy::math::Vec2;
use bevy::math::Vec3;
use bevy::transform::components::Transform;
use generation_core::PointCloud;
use generation_core::Seed;
use generation_core::occupancy::{Occupancy, OccupancyShape};
use rand::RngExt;

use super::config::{BuildingConfig, RoofStyle};
use super::elements::{
    Facade, FaceCutout, WallCtx, balcony_part, canopy_has_clearance, canopy_part, canopy_selected,
    door_part, enclosed_balcony_part, gate_part, wall_part, window_part,
};
use super::palette::{DOORS, ROOFS, WALLS, WINDOWS, pick};
use super::part::Part;
use super::roof::roof_part;

/// Цвета элементов здания.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuildingColors {
    /// Стены.
    pub wall: Color,
    /// Крыша (и парапет, и кровля мансарды).
    pub roof: Color,
    /// Окна (стекло).
    pub window: Color,
    /// Двери.
    pub door: Color,
    /// Акцент (ограждение балконов) — может быть отдельным.
    pub railing: Color,
}

/// Сгенерированное здание.
#[derive(Debug, Clone)]
pub struct Building {
    /// Конфигурация, из которой оно получено.
    pub config: BuildingConfig,
    /// Seed генерации (сохранён для отчёта).
    pub seed: Seed,

    /// Габариты: длина (X), ширина (Y), высота стен (Z).
    pub size: Vec3,
    /// Число этажей.
    pub floors: u32,
    /// Высота этажа.
    pub floor_height: f32,
    /// Число подъездов (входов с земли).
    pub entrance_count: u32,
    /// Entrance-facing side in the building's Z-up coordinate system.
    pub front: Facade,

    /// Тип крыши.
    pub roof: RoofStyle,
    /// Наклон скатов, градусы (0 для плоской).
    pub roof_pitch_deg: f32,
    /// Свес крыши.
    pub overhang: f32,
    /// Есть парапет.
    pub parapet: bool,
    /// Есть мансарда.
    pub dormer: bool,
    /// Whether to show water beneath the building in the standalone preview.
    pub over_water: bool,

    /// Цвета элементов.
    pub colors: BuildingColors,
    /// Корневая часть-дерево здания (этажи → стены → окна и т.д.).
    pub root: Part,
    /// Занимаемая часть территории (для terrains-generator).
    pub occupancy: Occupancy,
    /// Полное облако точек здания (в системе координат здания).
    pub point_cloud: PointCloud,
}

impl Building {
    /// Сгенерировать здание по конфигурации (детерминированно от seed).
    pub fn generate(config: &BuildingConfig) -> Building {
        if config.preset.is_special() {
            return super::special::generate(config);
        }
        if matches!(
            config.preset,
            super::config::BuildingPreset::LShaped | super::config::BuildingPreset::WithAnnex
        ) {
            return super::preset::generate(config);
        }
        Self::generate_rectangular(config)
    }

    pub(super) fn generate_rectangular(config: &BuildingConfig) -> Building {
        use super::config::BuildingPreset;
        let tall = config.preset.is_tall();
        let outbuilding = config.preset.is_outbuilding();
        let multi = config.preset == BuildingPreset::MultiEntranceApartment;
        let entrance_count = if multi {
            config
                .seed
                .with_label("entrance-count")
                .rng()
                .random_range(2..=4)
        } else {
            1
        };
        let resolved;
        let config = if tall {
            resolved = super::preset::tall_config(config);
            &resolved
        } else if outbuilding {
            resolved = super::preset::outbuilding_config(config);
            &resolved
        } else {
            config
        };
        let seed = config.seed;
        let mut rng = seed.rng();

        // --- габариты: от квадрата до прямоугольника 1:2 ---
        let short = rng.random_range(config.min_size..=config.max_size);
        let ratio = rng.random_range(1.0..=config.max_ratio);
        let long = (short * ratio).min(config.max_size);
        let swap = rng.random::<bool>();
        let (mut length, width) = if swap { (long, short) } else { (short, long) };
        if multi {
            length *= entrance_count as f32;
        }

        // --- этажи ---
        let floors = rng.random_range(config.min_floors..=config.max_floors);
        let floor_height = rng.random_range(config.floor_height_min..=config.floor_height_max);
        let wall_height = floor_height * floors as f32;

        // --- крыша ---
        let roof = if tall {
            RoofStyle::Flat
        } else {
            let styles = config.preset.roof_styles();
            styles[rng.random_range(0..styles.len())]
        };
        // Односкатным — заметно более пологий наклон (5–20°).
        let roof_pitch_deg = if roof == RoofStyle::Shed {
            rng.random_range(config.shed_pitch_min..=config.shed_pitch_max)
        } else if roof.is_pitched() {
            rng.random_range(config.roof_pitch_min..=config.roof_pitch_max)
        } else {
            0.0
        };
        let overhang = rng.random_range(config.roof_overhang_min..=config.roof_overhang_max);
        let parapet = roof == RoofStyle::Flat && rng.random::<f32>() < config.parapet_probability;
        let dormer = roof == RoofStyle::Mansard
            || (roof.is_pitched() && rng.random::<f32>() < config.dormer_probability);
        let windowless = outbuilding
            && config.seed.with_label("windowless").rng().random::<f32>()
                < config.windowless_probability;

        // --- цвета ---
        let mut colors = BuildingColors {
            wall: pick(&mut rng, &WALLS),
            roof: pick(&mut rng, &ROOFS),
            window: pick(&mut rng, &WINDOWS),
            door: pick(&mut rng, &DOORS),
            railing: pick(&mut rng, &DOORS),
        };

        if config.preset == BuildingPreset::Skyscraper {
            colors.wall = Color::srgb(0.38, 0.43, 0.48);
            colors.window = Color::srgb(0.30, 0.49, 0.61);
            colors.roof = Color::srgb(0.25, 0.28, 0.32);
        }
        match config.preset {
            BuildingPreset::Hangar => {
                colors.wall = Color::srgb(0.62, 0.65, 0.66);
                colors.roof = Color::srgb(0.34, 0.39, 0.42);
                colors.door = Color::srgb(0.27, 0.34, 0.37);
            }
            BuildingPreset::Garage => {
                colors.door = Color::srgb(0.30, 0.35, 0.39);
            }
            BuildingPreset::Barn => {
                colors.wall = Color::srgb(0.55, 0.20, 0.14);
                colors.roof = Color::srgb(0.29, 0.25, 0.22);
                colors.door = Color::srgb(0.36, 0.23, 0.13);
            }
            _ => {}
        }

        // --- построение дерева частей ---
        let mut root = Part::group("здание", colors.wall, Transform::IDENTITY);

        // Фасад с входной дверью — случайный.
        let front = if outbuilding {
            // Put wide gates at a short end; gable/barrel ridges then run
            // along the long building axis, facing the entrance.
            match (length >= width, rng.random::<bool>()) {
                (true, true) => Facade::East,
                (true, false) => Facade::West,
                (false, true) => Facade::North,
                (false, false) => Facade::South,
            }
        } else if multi {
            if rng.random::<bool>() {
                Facade::North
            } else {
                Facade::South
            }
        } else {
            Facade::ALL[rng.random_range(0..Facade::ALL.len())]
        };
        let entrance_offsets: Vec<f32> = (0..entrance_count)
            .map(|i| {
                if multi {
                    -length * 0.5 + (i as f32 + 0.5) * length / entrance_count as f32
                } else {
                    0.0
                }
            })
            .collect();

        let balcony_facades = balcony_facades(roof, front);
        // Choose the apartment facade plan once and repeat it on every upper
        // floor. A multi-entrance block has one independently chosen stack per section.
        let mut layout_rng = seed.with_label("stacked-balconies").rng();
        let stacked_balconies: Vec<(Facade, f32)> = if tall {
            entrance_offsets
                .iter()
                .filter_map(|&center| {
                    if layout_rng.random::<f32>() >= config.balcony_probability {
                        return None;
                    }
                    let facade = if multi {
                        if layout_rng.random::<bool>() {
                            Facade::North
                        } else {
                            Facade::South
                        }
                    } else {
                        balcony_facades[layout_rng.random_range(0..balcony_facades.len())]
                    };
                    let offset = if multi {
                        center + length / entrance_count as f32 * 0.25
                    } else {
                        0.0
                    };
                    Some((facade, offset))
                })
                .collect()
        } else {
            Vec::new()
        };
        for floor_idx in 0..floors {
            // На не-первом этаже с некоторой вероятностью появится балкон
            // на одном из фасадов.
            let balconies = if tall {
                if floor_idx > 0 {
                    stacked_balconies.clone()
                } else {
                    Vec::new()
                }
            } else if floor_idx > 0
                && !balcony_facades.is_empty()
                && rng.random::<f32>() < config.balcony_probability
            {
                vec![(
                    balcony_facades[rng.random_range(0..balcony_facades.len())],
                    0.0,
                )]
            } else {
                Vec::new()
            };

            let mut floor = Part::group(
                "этаж",
                colors.wall,
                Transform::from_xyz(0.0, 0.0, floor_idx as f32 * floor_height),
            );

            for facade in Facade::ALL {
                // North/South стены короче на свою толщину: торцы упираются во
                // внутренние грани East/West стен, углы не «наслаиваются»
                // (иначе меш в меше и мерцание на углах).
                let length_along = match facade {
                    Facade::North | Facade::South => length - 2.0 * config.wall_thickness,
                    Facade::East | Facade::West => width,
                };
                let ctx = WallCtx {
                    facade,
                    center: wall_center(facade, length, width, config.wall_thickness),
                    thickness: config.wall_thickness,
                };

                let balcony_offsets: Vec<f32> = balconies
                    .iter()
                    .filter(|(f, _)| *f == facade)
                    .map(|(_, offset)| *offset)
                    .collect();

                // Окна: случайное число (немного), случайная ширина (высота
                // общая), ровный ряд по горизонтали одного этажа, сдвиг по
                // вертикали от этажа к этажу. Зоны двери и балкона не
                // пересекаются, от углов и между собой окна не вплотную.
                let mut reserved: Vec<(f32, f32)> = Vec::new();
                if floor_idx == 0 && facade == front {
                    let half = config.door_width * 0.5 + 0.6;
                    reserved.extend(
                        entrance_offsets
                            .iter()
                            .map(|&offset| (offset - half, offset + half)),
                    );
                }
                let reserved_balconies = if tall { &stacked_balconies } else { &balconies };
                for &(_, offset) in reserved_balconies.iter().filter(|(f, _)| *f == facade) {
                    let half = config.balcony_width * 0.5 + 0.5;
                    reserved.push((offset - half, offset + half));
                }
                let mut entrance_windows = Vec::new();
                if tall && floor_idx > 0 && facade == front {
                    let mut rng = seed.with_label("above-entrance-windows").rng();
                    for &center in &entrance_offsets {
                        let half = config.window_width * 0.5 + 0.15;
                        if rng.random::<f32>() < 0.8
                            && reserved
                                .iter()
                                .all(|&(a, b)| center + half <= a || center - half >= b)
                        {
                            entrance_windows.push(WindowSpec {
                                center,
                                width: config.window_width,
                                z_from_center: 0.0,
                            });
                            let spacing = (config.window_gap * 0.5).max(0.15);
                            reserved.push((center - half - spacing, center + half + spacing));
                        }
                    }
                }
                let mut windows = window_specs(
                    seed.with_label(&format!(
                        "окна-{}-{}",
                        if tall { 0 } else { floor_idx },
                        facade.label()
                    )),
                    length_along,
                    config,
                    &reserved,
                );
                windows.extend(entrance_windows);
                if outbuilding {
                    // Utility buildings have sparse, high-set side windows.
                    if facade == front || windowless {
                        windows.clear();
                    }
                    windows.truncate(if config.preset == BuildingPreset::Hangar {
                        3
                    } else {
                        1
                    });
                    for window in &mut windows {
                        window.z_from_center = floor_height * 0.22;
                    }
                }

                // Проёмы на внешней грани стены (в локальных координатах от
                // центра стены) — чтобы облако стены не дублировало точки
                // окон, дверей и балкона.
                let hz = floor_height * 0.5;
                let pad = 0.08;
                let mut cutouts: Vec<FaceCutout> = Vec::new();
                cutouts.extend(windows.iter().map(|w| w.cutout(config.window_height)));
                if floor_idx == 0 && facade == front {
                    for &offset in &entrance_offsets {
                        // Дверь: от пола этажа до верха двери.
                        cutouts.push(FaceCutout {
                            along_min: offset - config.door_width * 0.5 - pad,
                            along_max: offset + config.door_width * 0.5 + pad,
                            z_min: -hz,
                            z_max: -hz + config.door_height + pad,
                        });
                    }
                }
                for &offset in &balcony_offsets {
                    // Дверь на балкон: только её саму, чтобы стена вокруг
                    // двери сохранила облако точек.
                    let (threshold, bdoor_h) = super::elements::balcony_door(config, floor_height);
                    cutouts.push(FaceCutout {
                        along_min: offset - config.door_width * 0.5 - pad,
                        along_max: offset + config.door_width * 0.5 + pad,
                        z_min: threshold - floor_height * 0.5 - pad,
                        z_max: threshold - floor_height * 0.5 + bdoor_h + 0.14 + pad,
                    });
                }

                let mut wall = wall_part(
                    &ctx,
                    length_along,
                    floor_height,
                    colors.wall,
                    config,
                    &cutouts,
                );

                for w in &windows {
                    wall = wall.child(window_part(
                        &ctx,
                        w.center,
                        w.z_from_center,
                        w.width,
                        colors.window,
                        config,
                    ));
                }

                for &offset in &balcony_offsets {
                    let enclosed = canopy_selected(
                        config,
                        &format!(
                            "enclosed-balcony-{}-{}-{offset}",
                            if tall { 0 } else { floor_idx },
                            facade.label()
                        ),
                        config.enclosed_balcony_probability,
                    );
                    let mut balcony = if enclosed {
                        enclosed_balcony_part(
                            &ctx,
                            floor_height,
                            colors.door,
                            colors.wall,
                            colors.window,
                            config,
                        )
                    } else {
                        balcony_part(
                            &ctx,
                            floor_height,
                            colors.door,
                            colors.wall,
                            canopy_selected(
                                config,
                                &format!(
                                    "balcony-canopy-{}-{}-{offset}",
                                    if tall { 0 } else { floor_idx },
                                    facade.label()
                                ),
                                config.balcony_canopy_probability,
                            ),
                            config,
                        )
                    };
                    balcony.transform.translation += facade.along() * offset;
                    wall = wall.child(balcony);
                }

                if floor_idx == 0 && facade == front {
                    for &offset in &entrance_offsets {
                        // Дверь: низ коробки — на уровне пола этажа (земли).
                        let mut door = if outbuilding {
                            gate_part(
                                &ctx,
                                floor_height,
                                colors.door,
                                config.preset == BuildingPreset::Barn,
                                config,
                            )
                        } else {
                            door_part(
                                &ctx,
                                (config.door_height + 0.14) * 0.5 - floor_height * 0.5,
                                colors.door,
                                config.door_height,
                                config,
                            )
                        };
                        door.transform.translation += facade.along() * offset;
                        wall = wall.child(door);
                        if canopy_selected(config, "door-canopy", config.door_canopy_probability)
                            && canopy_has_clearance(
                                config.door_height + 0.14,
                                config.door_height + 0.28,
                                wall_height - config.roof_thickness,
                            )
                        {
                            let mut canopy = canopy_part(
                                &ctx,
                                config.door_width + 0.5,
                                0.75,
                                config.door_height + 0.28 - floor_height * 0.5,
                                colors.roof,
                                config,
                            );
                            canopy.transform.translation += facade.along() * offset;
                            wall = wall.child(canopy);
                        }
                    }
                }

                floor = floor.child(wall);
            }

            root = root.child(floor);
        }

        // Крыша.
        let mut roof_config;
        let roof_details = if windowless {
            roof_config = config.clone();
            roof_config.gable_window_probability = 0.0;
            &roof_config
        } else {
            config
        };
        let roof_part = roof_part(
            length,
            width,
            wall_height,
            roof,
            overhang,
            roof_pitch_deg,
            parapet,
            dormer,
            front,
            &colors,
            roof_details,
        );
        root = root.child(roof_part);

        // Занимаемая территория (с небольшим запасом под свесы).
        let occupancy = Occupancy {
            center: Vec2::ZERO,
            rotation: 0.0,
            shape: OccupancyShape::Square {
                half_extent: Vec2::new(length * 0.5 + overhang + 0.2, width * 0.5 + overhang + 0.2),
            },
        };

        let point_cloud = root.collect_cloud();

        Building {
            config: config.clone(),
            seed,
            size: Vec3::new(length, width, wall_height),
            floors,
            floor_height,
            entrance_count,
            front,
            roof,
            roof_pitch_deg,
            overhang,
            parapet,
            dormer,
            over_water: false,
            colors,
            root,
            occupancy,
            point_cloud,
        }
    }

    /// Высота с учётом крыши (для камеры).
    pub fn total_height(&self) -> f32 {
        self.elements()
            .flat_map(|element| {
                element.part.faces.iter().flat_map(move |face| {
                    face.points()
                        .iter()
                        .map(move |&p| element.transform.transform_point3(p).z)
                })
            })
            .fold(self.size.z, f32::max)
    }

    /// Диаметр (габарит по основанию) для камеры.
    pub fn footprint_diagonal(&self) -> f32 {
        (self.size.x + self.overhang * 2.0).hypot(self.size.y + self.overhang * 2.0)
    }
}

/// Центр стены по толщине (мировые координаты здания).
fn wall_center(facade: Facade, length: f32, width: f32, thickness: f32) -> Vec3 {
    let t = thickness * 0.5;
    match facade {
        Facade::North => Vec3::new(0.0, width * 0.5 - t, 0.0),
        Facade::South => Vec3::new(0.0, -width * 0.5 + t, 0.0),
        Facade::East => Vec3::new(length * 0.5 - t, 0.0, 0.0),
        Facade::West => Vec3::new(-length * 0.5 + t, 0.0, 0.0),
    }
}

/// Окно этажа на фасаде.
pub(super) struct WindowSpec {
    /// Смещение центра вдоль стены.
    pub(super) center: f32,
    /// Ширина окна (высота — общая из конфигурации).
    pub(super) width: f32,
    /// Смещение центра по вертикали от центра стены.
    pub(super) z_from_center: f32,
}

impl WindowSpec {
    pub(super) fn cutout(&self, height: f32) -> FaceCutout {
        FaceCutout {
            along_min: self.center - self.width * 0.5 - 0.08,
            along_max: self.center + self.width * 0.5 + 0.08,
            z_min: self.z_from_center - height * 0.5 - 0.08,
            z_max: self.z_from_center + height * 0.5 + 0.08,
        }
    }
}

/// Разложить окна вдоль стены (детерминировано от `seed`).
///
/// Окон намеренно немного; они одинаковой высоты, но случайной ширины и
/// ровным рядом по горизонтали в пределах этажа; от этажа к этажу ряд может
/// сдвигаться по вертикали. Зоны `reserved` (дверь/балкон) пропускаются,
/// от углов — запас.
pub(super) fn window_specs(
    seed: Seed,
    length_along: f32,
    config: &BuildingConfig,
    reserved: &[(f32, f32)],
) -> Vec<WindowSpec> {
    if config.preset.is_tall() {
        let usable = length_along - 2.0 * config.window_margin;
        let count = ((usable + config.window_gap) / (config.window_width + config.window_gap))
            .floor()
            .max(0.0) as usize;
        let span = count as f32 * (config.window_width + config.window_gap) - config.window_gap;
        return (0..count)
            .filter_map(|i| {
                let center = -span * 0.5
                    + config.window_width * 0.5
                    + i as f32 * (config.window_width + config.window_gap);
                let half = config.window_width * 0.5 + 0.15;
                if reserved
                    .iter()
                    .any(|(a, b)| center + half > *a && center - half < *b)
                {
                    return None;
                }
                Some(WindowSpec {
                    center,
                    width: config.window_width,
                    z_from_center: 0.0,
                })
            })
            .collect();
    }
    let mut rng = seed.rng();
    const MIN_W: f32 = 0.6;
    const MAX_W: f32 = 1.35;
    const GAP: f32 = 0.55;
    let corner = config.window_margin.max(0.9);

    let usable = length_along - 2.0 * corner;
    if usable <= MIN_W + GAP {
        return Vec::new();
    }

    // Свободные сегменты: весь ряд минус зарезервированные зоны.
    let lo = -usable * 0.5;
    let hi = usable * 0.5;
    let mut right = lo;
    let mut segments: Vec<(f32, f32)> = Vec::new();
    for &(a, b) in reserved {
        let a = a.max(lo);
        let b = b.min(hi);
        if b <= a {
            continue;
        }
        if right < a {
            segments.push((right, a));
        }
        right = right.max(b);
    }
    if right < hi {
        segments.push((right, hi));
    }
    segments.retain(|&(a, b)| b - a >= MIN_W + GAP);
    if segments.is_empty() {
        return Vec::new();
    }

    // Число окон — заметно меньше максимума (окон должно быть «поменьше»).
    let cap: usize = segments
        .iter()
        .map(|&(a, b)| ((b - a - GAP) / (MIN_W + GAP)).max(0.0).floor() as usize)
        .sum();
    if cap == 0 {
        return Vec::new();
    }
    let k = ((cap as f32) * rng.random_range(0.35..0.8))
        .round()
        .max(1.0) as usize;
    let k = k.min(cap);

    // Все окна этажа — одна строка по вертикали (сдвиг общий для фасада).
    let z_shift = rng.random_range(-0.3..0.15);
    let total: f32 = segments.iter().map(|&(a, b)| b - a).sum();

    let mut windows = Vec::new();
    let mut remaining = k;
    for &(a, b) in &segments {
        if remaining == 0 {
            break;
        }
        let n_seg = if segments.len() == 1 {
            remaining
        } else {
            ((((k as f32) * (b - a)) / total).round() as usize).min(remaining)
        };
        if n_seg == 0 {
            continue;
        }
        remaining -= n_seg;
        let n_seg = n_seg.min(((b - a) / (MIN_W + GAP)).floor() as usize);
        if n_seg == 0 {
            continue;
        }
        let slot = (b - a) / n_seg as f32;
        for i in 0..n_seg {
            let width = rng.random_range(MIN_W..MAX_W).min(slot - GAP);
            let jitter = rng.random_range(-0.5..0.5) * (slot - width - GAP).min(slot * 0.3);
            let center = a + slot * (i as f32 + 0.5) + jitter;
            windows.push(WindowSpec {
                center,
                width,
                z_from_center: z_shift,
            });
        }
    }
    windows
}

/// Prefer facades without runoff; hip roofs allow balconies on every facade.
pub fn balcony_facades(roof: RoofStyle, entrance: Facade) -> Vec<Facade> {
    match roof {
        RoofStyle::Gable | RoofStyle::HalfHipGable | RoofStyle::Barrel | RoofStyle::Gambrel => {
            Facade::ALL
                .into_iter()
                .filter(|f| f.outward().dot(entrance.outward()).abs() > 0.9)
                .collect()
        }
        RoofStyle::Shed => Facade::ALL
            .into_iter()
            .filter(|f| f.outward().dot(entrance.outward()) > -0.9)
            .collect(),
        _ => Facade::ALL.to_vec(),
    }
}
