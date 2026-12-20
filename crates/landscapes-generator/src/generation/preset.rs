//! Пресеты ландшафта: архетипы и детерминированный разброс от seed.
//!
//! Идея — как в `plants-generator`: генерация строит один и тот же тип данных
//! ([`LandscapeConfig`]), но в рамках архетипа ([`LandscapePreset`]) параметры
//! берутся из эталона и ограниченно «дрожат» от seed. `resolve(preset, seed)` —
//! чистая функция: один и тот же пресет и seed всегда дают одну и ту же
//! конфигурацию.
//!
use bevy::ecs::resource::Resource;
use bevy::math::Vec2;
use generation_core::Seed;
use rand::RngExt;
use rand::rngs::StdRng;

use super::config::{BasePlane, GroundMaterial, LandscapeConfig, Longitudinal, TerrainNoise};
use super::curve::{Curve, warped_contour, winding_path};
use super::features::{BowlFeature, ChannelFeature, StepFeature, TerrainFeature};
use super::profile::Profile;

/// Единый каталог для CLI, переключателя, файловых манифестов и генератора.
macro_rules! landscapes {
    ($($name:ident => ($id:literal, $label:literal, $wet:literal)),+ $(,)?) => {
        #[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub enum LandscapePreset { #[default] $($name,)+ }
        impl LandscapePreset {
            pub const ALL: [Self; [$($id,)+].len()] = [$(Self::$name,)+];
            pub const fn label(self) -> &'static str { match self { $(Self::$name => $label,)+ } }
            pub const fn kind(self) -> &'static str { match self { $(Self::$name => $id,)+ } }
            pub const fn has_water(self) -> bool { match self { $(Self::$name => $wet,)+ } }
            pub fn from_kind(kind: &str) -> Option<Self> {
                Self::ALL.into_iter().find(|p| p.kind() == kind)
            }
        }
    }
}

landscapes! {
    Plain => ("plain", "равнина", false),
    Slope => ("slope", "склон", false),
    PlainSlope => ("plain-slope", "равнина-склон", false),
    MultiLevel => ("multi-level", "разноуровневая территория", false),
    CanyonLedge => ("canyon-ledge", "уступ каньона", false),
    Gorge => ("gorge", "сухое ущелье", false),
    River => ("river", "речка", true),
    Pond => ("pond", "пруд", true),
    Shore => ("shore", "берег реки/озера", true),
    SlopingRiver => ("sloping-river", "наклонная речка", true),
    Waterfalls => ("waterfall", "водопады", true),
    Hills => ("hills", "холмы", false),
    Desert => ("desert", "пустыня", false),
    Dunes => ("dunes", "дюны", false),
    GentleSlope => ("gentle-slope", "пологий склон", false),
    WetGorge => ("wet-gorge", "ущелье с водой", true),
    WideRiver => ("wide-river", "широкая река", true),
    SlopingWideRiver => ("sloping-wide-river", "наклонная широкая река", true),
    MountainStream => ("mountain-stream", "горная речка", true),
    SlopingWaterfalls => ("sloping-waterfall", "водопад на склоне", true),
    Sea => ("sea", "море", true),
    Ridge => ("ridge", "скалистый гребень", false),
    CliffCoast => ("cliff-coast", "обрывистый берег", true),
    Quarry => ("quarry", "карьер", false),
    RockyPlain => ("rocky-plain", "каменистая равнина", false),
    Rocks => ("rocks", "скалы", false),
    Saddle => ("saddle", "седловая точка", false),
    Plateau => ("plateau", "плато", false),
    Snowfield => ("snowfield", "снежные пустоши", false),
    Glacier => ("glacier", "ледник", false),
    GlacierTongue => ("glacier-tongue", "выступ ледника в море", true),
    Island => ("island", "островок", true),
}

impl LandscapePreset {
    /// Следующий пресет по кругу.
    pub fn next(self) -> Self {
        match Self::ALL.iter().position(|&p| p == self) {
            Some(i) => Self::ALL[(i + 1) % Self::ALL.len()],
            None => Self::ALL[0],
        }
    }

    /// Разобрать пресет из имени (для CLI и тестов).
    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.to_lowercase();
        if let Some(preset) = Self::ALL
            .into_iter()
            .find(|p| p.kind() == name || p.label() == name)
        {
            return Some(preset);
        }
        match name.as_str() {
            "plain" | "равнина" | "ровнина" => Some(Self::Plain),
            "slope" | "склон" => Some(Self::Slope),
            "plainslope" | "равнина-склон" | "равнина_склон" => {
                Some(Self::PlainSlope)
            }
            "multilevel" | "разноуровневая" | "террасы" | "терраса" => {
                Some(Self::MultiLevel)
            }
            "canyon" | "уступ каньона" | "уступ" => Some(Self::CanyonLedge),
            "gorge" | "ущелье" | "каньон" => Some(Self::Gorge),
            "река" => Some(Self::WideRiver),
            "горная река" => Some(Self::MountainStream),
            "river" | "речка" => Some(Self::River),
            "pond" | "пруд" | "озеро" => Some(Self::Pond),
            "shore" | "берег" => Some(Self::Shore),
            "slopingriver" | "наклонная река" => Some(Self::SlopingRiver),
            "waterfall" | "waterfalls" | "водопад" | "водопады" => {
                Some(Self::Waterfalls)
            }
            "hills" | "холмы" => Some(Self::Hills),
            "desert" | "пустыня" | "ровная пустыня" => Some(Self::Desert),
            "dunes" | "дюны" | "барханы" | "песчаные дюны" => {
                Some(Self::Dunes)
            }
            _ => None,
        }
    }
}

/// Полностью разрешённая конфигурация пресета `preset` от `seed`.
pub fn resolve(preset: LandscapePreset, seed: Seed) -> LandscapeConfig {
    let mut cfg = match preset {
        LandscapePreset::Plain => plain(seed),
        LandscapePreset::Slope => slope(seed),
        LandscapePreset::PlainSlope => plain_slope(seed),
        LandscapePreset::MultiLevel => multi_level(seed),
        LandscapePreset::CanyonLedge => canyon_ledge(seed),
        LandscapePreset::Gorge | LandscapePreset::WetGorge => gorge(seed, preset.has_water()),
        LandscapePreset::GentleSlope => {
            let mut cfg = slope(seed);
            let dir = Vec2::from_angle(range(
                &mut rng_for(preset, seed),
                0.0,
                std::f32::consts::TAU,
            ));
            let grade = range(&mut seed.with_label("grade").rng(), 0.025, 0.095);
            cfg.base = BasePlane {
                z0: 6.0,
                gx: dir.x * grade,
                gy: dir.y * grade,
            };
            cfg
        }
        LandscapePreset::WideRiver | LandscapePreset::SlopingWideRiver => {
            wide_river(seed, preset == LandscapePreset::SlopingWideRiver)
        }
        LandscapePreset::MountainStream | LandscapePreset::SlopingWaterfalls => {
            mountain_water(seed, preset == LandscapePreset::MountainStream)
        }
        LandscapePreset::CliffCoast => shore(seed, true),
        LandscapePreset::Island
        | LandscapePreset::GlacierTongue
        | LandscapePreset::Quarry
        | LandscapePreset::Plateau => enclosed(preset, seed),
        LandscapePreset::Ridge
        | LandscapePreset::Rocks
        | LandscapePreset::Saddle
        | LandscapePreset::Sea
        | LandscapePreset::Snowfield
        | LandscapePreset::Glacier
        | LandscapePreset::RockyPlain => highlands(preset, seed),
        LandscapePreset::River => river(seed),
        LandscapePreset::Pond => pond(seed),
        LandscapePreset::Shore => shore(seed, false),
        LandscapePreset::SlopingRiver => sloping_river(seed),
        LandscapePreset::Waterfalls => waterfalls(seed),
        LandscapePreset::Hills => hills(seed),
        LandscapePreset::Desert => desert(seed),
        LandscapePreset::Dunes => dunes(seed),
    };
    use LandscapePreset::*;
    cfg.material = match preset {
        Sea | Desert | Dunes => GroundMaterial::Sand,
        CanyonLedge | Gorge | Plateau => GroundMaterial::Sandstone,
        WetGorge | MountainStream | Ridge | Rocks | Saddle | RockyPlain | CliffCoast | Quarry
        | Island => GroundMaterial::Rock,
        Snowfield => GroundMaterial::Snow,
        Glacier | GlacierTongue => GroundMaterial::Ice,
        _ => GroundMaterial::Earth,
    };
    cfg.seed = seed;
    cfg.label = preset.label().to_string();
    cfg
}

/// Детерминированный поток случайности пресета.
fn rng_for(preset: LandscapePreset, seed: Seed) -> StdRng {
    seed.with_label(preset.label()).rng()
}

/// Диапазон случайной величины.
fn range<R: rand::Rng + ?Sized>(rng: &mut R, lo: f32, hi: f32) -> f32 {
    rng.random_range(lo..=hi)
}

/// Базовый шум каменистости с «дыханием» от seed. Разброс частоты и
/// амплитуды сознательно широкий и смещён в сторону бóльших значений —
/// поверхность получается каменистой, а не ровной.
fn rocky(preset: LandscapePreset, seed: Seed, amp: (f32, f32), freq: (f32, f32)) -> TerrainNoise {
    let mut rng = rng_for(preset, seed);
    TerrainNoise {
        octaves: 6,
        frequency: range(&mut rng, freq.0, freq.1),
        lacunarity: 2.0,
        persistence: 0.5,
        amplitude: range(&mut rng, amp.0, amp.1),
    }
}

/// Случайная точка на грани карты (любое направление входа/выхода линии).
fn edge_point(rng: &mut StdRng) -> Vec2 {
    let half = 60.0;
    match rng.random_range(0usize..4) {
        0 => Vec2::new(rng.random_range(-half..half), half),
        1 => Vec2::new(rng.random_range(-half..half), -half),
        2 => Vec2::new(half, rng.random_range(-half..half)),
        _ => Vec2::new(-half, rng.random_range(-half..half)),
    }
}

/// Две случайные точки на гранях, удалённые друг от друга не меньше
/// `min_span` — чтобы линия/русло действительно пересекало карту.
fn random_span(rng: &mut StdRng, min_span: f32) -> (Vec2, Vec2) {
    loop {
        let a = edge_point(rng);
        let b = edge_point(rng);
        if a.distance(b) >= min_span && ((a + b) * 0.5).abs().max_element() < 25.0 {
            return (a, b);
        }
    }
}

/// Число изгибов задаёт общий характер линии. Отклонения каждого узла
/// независимы. У сухих уступов поверх сплайна есть мелкие изломы.
fn varied_path(start: Vec2, end: Vec2, amp: f32, seed: Seed, dry: bool) -> Curve {
    let mut rng = seed.with_label("line-shape").rng();
    let bends = rng.random_range(0..=5usize);
    let amplitude = amp * range(&mut rng, 0.1, 1.0);
    let samples = if dry { 96 / (bends + 1) } else { 16 };
    let curve = winding_path(start, end, amplitude, bends, samples, seed);
    if !dry {
        return curve;
    }
    let normal = (end - start).normalize().perp();
    let mut points = curve.points;
    let last = points.len() - 1;
    for point in &mut points[1..last] {
        *point += normal * range(&mut rng, -0.65, 0.65);
    }
    Curve::new_open(points)
}

fn seam_through(center: Vec2, angle: f32, amplitude: f32, seed: Seed) -> Curve {
    let d = Vec2::from_angle(angle) * 90.0;
    varied_path(center - d, center + d, amplitude, seed, true)
}

/// Узлы переменной полуширины русла вдоль оси `(t, полуширина)` вокруг
/// среднего значения — русло/ущелье разной ширины в разных частях.
fn width_nodes(rng: &mut StdRng, mean: f32, spread: f32, min: f32) -> Option<Vec<Vec2>> {
    let n = rng.random_range(3usize..=5);
    let nodes: Vec<Vec2> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let w = (mean + rng.random_range(-1.0..1.0) * spread).max(min);
            Vec2::new(t, w)
        })
        .collect();
    Some(nodes)
}

/// Равнина.
fn plain(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::Plain, seed);
    LandscapeConfig {
        seed,
        base: BasePlane::flat(range(&mut rng, 2.0, 5.0)),
        noise: rocky(LandscapePreset::Plain, seed, (0.5, 1.1), (0.05, 0.1)),
        ..default_config()
    }
}

/// Склон: наклон плоскости — в случайном направлении.
fn slope(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::Slope, seed);
    let g = range(&mut rng, 0.09, 0.45) * if rng.random::<bool>() { 1.0 } else { -1.0 };
    let use_x = rng.random::<bool>();
    let (gx, gy) = if use_x { (g, 0.0) } else { (0.0, g) };
    let mut cfg = LandscapeConfig {
        seed,
        base: BasePlane { z0: 15.0, gx, gy },
        noise: rocky(LandscapePreset::Slope, seed, (0.5, 1.2), (0.07, 0.14)),
        ..default_config()
    };
    cfg.base.z0 = range(&mut rng, 10.0, 18.0);
    cfg
}

/// Равнина — склон: одна слегка изогнутая линия, с одной стороны плоско,
/// с другой — уклон.
fn plain_slope(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::PlainSlope, seed);
    let y0 = range(&mut rng, -35.0, 35.0);
    let angle = range(&mut rng, -0.4, 0.4);
    let slope = range(&mut rng, 0.045, 0.38);
    let band = range(&mut rng, 12.0, 22.0);
    let step = TerrainFeature::Step(StepFeature {
        curve: seam_through(
            Vec2::new(0.0, y0),
            angle,
            range(&mut rng, 8.0, 14.0),
            seed.with_label("равнина-склон-линия"),
        ),
        profile: Profile::plain_to_slope(slope, band),
    });

    LandscapeConfig {
        seed,
        base: BasePlane::flat(range(&mut rng, 5.0, 9.0)),
        features: vec![step],
        noise: rocky(LandscapePreset::PlainSlope, seed, (0.5, 1.0), (0.06, 0.12)),
        ..default_config()
    }
}

/// Разноуровневая территория: 2–3 террасы на разных высотах. Террасы не
/// обязаны быть параллельными — у каждой свой угол и лёгкая кривизна.
fn multi_level(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::MultiLevel, seed);
    let levels = if rng.random::<f32>() < 0.55 { 2 } else { 3 };
    // Разные высоты уступов; направление подъёма — вверх или вниз.
    let dir = if rng.random::<bool>() { 1.0 } else { -1.0 };
    // Случайные позиции линий (по «вдоль»-координате).
    let mut positions: Vec<f32> = (0..levels).map(|_| range(&mut rng, -42.0, 42.0)).collect();
    positions.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let mut features = Vec::with_capacity(levels);
    for (k, &off) in positions.iter().enumerate() {
        let drop = dir * range(&mut rng, 1.5, 11.0);
        let width = range(&mut rng, 3.0, 10.0);
        let angle = range(&mut rng, -0.6, 0.6);
        let amp = range(&mut rng, 7.0, 13.0);
        features.push(TerrainFeature::Step(StepFeature {
            curve: seam_through(
                Vec2::new(0.0, off),
                angle,
                amp,
                seed.with_label("терраса").child(k as u64),
            ),
            profile: Profile::step_flat(drop, width, true),
        }));
    }

    LandscapeConfig {
        seed,
        base: BasePlane::flat(range(&mut rng, 4.0, 7.0)),
        features,
        noise: rocky(LandscapePreset::MultiLevel, seed, (0.6, 1.2), (0.07, 0.13)),
        ..default_config()
    }
}

/// Уступ каньона: длинный извилистый обрыв между двумя уровнями.
fn canyon_ledge(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::CanyonLedge, seed);
    let (start, end) = random_span(&mut rng, 80.0);
    let drop = -range(&mut rng, 4.0, 30.0);
    let width = range(&mut rng, 1.2, 3.0);
    let feature = TerrainFeature::Step(StepFeature {
        curve: varied_path(
            start,
            end,
            range(&mut rng, 9.0, 16.0),
            seed.with_label("уступ-ось"),
            true,
        ),
        profile: Profile::step_flat(drop, width, false),
    });

    LandscapeConfig {
        seed,
        base: BasePlane::flat(range(&mut rng, 13.0, 19.0)),
        features: vec![feature],
        // Скалистый обрыв: шум помельче и посильнее.
        noise: rocky(LandscapePreset::CanyonLedge, seed, (0.7, 1.5), (0.09, 0.16)),
        ..default_config()
    }
}

/// Высокие стены с двух сторон. Тип ущелья явно задаёт наличие воды.
/// Зазор — гладкий V/корыто (без «борозд»), ширина меняется вдоль оси,
/// стены — сухие пологие пандусы до базового плато.
fn gorge(seed: Seed, wet: bool) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::Gorge, seed);
    let (start, end) = random_span(&mut rng, 60.0);
    let base_h = range(&mut rng, 9.0, 32.0);
    let water = range(&mut rng, 2.0, 3.5).min(base_h - 1.0);
    let half_width = range(&mut rng, 7.5, 12.0);
    let width_spread = range(&mut rng, 3.75, 6.0);
    let channel = TerrainFeature::Channel(ChannelFeature {
        curve: varied_path(
            start,
            end,
            range(&mut rng, 9.0, 14.0),
            seed.with_label("ущелье-ось"),
            !wet,
        ),
        half_width,
        width_nodes: width_nodes(&mut rng, half_width, width_spread, 3.75),
        bank: range(&mut rng, 9.0, 15.0),
        bank_top: base_h + range(&mut rng, 2.0, 4.0),
        depth: range(&mut rng, 7.5, 10.5),
        wet,
        water: Longitudinal::Flat { water },
    });

    LandscapeConfig {
        seed,
        base: BasePlane::flat(base_h),
        features: vec![channel],
        noise: rocky(LandscapePreset::Gorge, seed, (0.7, 1.5), (0.09, 0.16)),
        ..default_config()
    }
}

/// Речка: широкое извилистое русло, идёт от любой грани карты к любой.
/// Вода — в русле (дно), берега — сухие пологие склоны невысокой подрезки.
fn river(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::River, seed);
    let (start, end) = random_span(&mut rng, 60.0);
    let base_h = range(&mut rng, 4.2, 5.8);
    // Вода держится заметно ниже поймы, чтобы берега были невысокими.
    let water = range(&mut rng, 2.4, 3.6).min(base_h - 0.5);
    let half_width = range(&mut rng, 6.0, 8.5);
    let width_spread = range(&mut rng, 1.0, 2.0);
    let channel = TerrainFeature::Channel(ChannelFeature {
        curve: varied_path(
            start,
            end,
            range(&mut rng, 11.0, 17.0),
            seed.with_label("речка-ось"),
            false,
        ),
        half_width,
        width_nodes: width_nodes(&mut rng, half_width, width_spread, 4.0),
        bank: range(&mut rng, 7.0, 11.0),
        bank_top: base_h + range(&mut rng, 1.5, 3.0),
        depth: range(&mut rng, 1.4, 2.0),
        wet: true,
        water: Longitudinal::Flat { water },
    });

    LandscapeConfig {
        seed,
        base: BasePlane::flat(base_h),
        features: vec![channel],
        noise: rocky(LandscapePreset::River, seed, (0.4, 0.9), (0.06, 0.11)),
        ..default_config()
    }
}

/// Пруд: крупная замкнутая «живая» чаша с пологими берегами и водой
/// до самой кромки (подводная отмель, без сухих «колец»-ступенек).
fn pond(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::Pond, seed);
    let center = Vec2::new(range(&mut rng, -6.0, 6.0), range(&mut rng, -6.0, 6.0));
    let rx = range(&mut rng, 23.0, 29.0);
    let ry = range(&mut rng, 27.0, 34.0);
    let contour_pts = warped_contour(
        center,
        rx,
        ry,
        range(&mut rng, 0.32, 0.48),
        128,
        seed.with_label("пруд-контур"),
    );
    let contour = Curve::new_closed(contour_pts);
    // Внешняя береговая полоса плавно соединяет урез с окружающей сушей.
    let base_h = range(&mut rng, 6.0, 7.2);
    let water = range(&mut rng, 3.2, 4.2).min(base_h - 1.0);
    let bowl = TerrainFeature::Bowl(BowlFeature {
        contour,
        reach: rx.min(ry) * 0.7,
        water_level: water,
        max_depth: range(&mut rng, 2.4, 3.4),
        bottom: range(&mut rng, 2.2, 3.2),
        shore: range(&mut rng, 0.15, 0.28),
        rim: range(&mut rng, 8.0, 13.0),
    });

    let mut features = vec![bowl];
    if rng.random_bool(0.5) {
        let start = edge_point(&mut rng);
        features.push(TerrainFeature::Channel(ChannelFeature {
            curve: varied_path(start, center, 7.0, seed.with_label("inlet"), false),
            half_width: 3.0,
            width_nodes: width_nodes(&mut rng, 3.0, 0.5, 2.5),
            bank: 10.0,
            bank_top: base_h + 0.5,
            depth: 1.2,
            wet: true,
            water: Longitudinal::Flat { water },
        }));
    }
    LandscapeConfig {
        seed,
        base: BasePlane::flat(base_h),
        water_level: Some(water),
        features,
        noise: rocky(LandscapePreset::Pond, seed, (0.35, 0.8), (0.06, 0.11)),
        ..default_config()
    }
}

/// Единый монотонный поперечный профиль вместо канавки, оставлявшей
/// полоску суши между затопленным склоном и урезом.
fn shore(seed: Seed, cliff: bool) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::Shore, seed);
    let water = range(&mut rng, 0.8, 1.6);
    let dir = if rng.random() { Vec2::X } else { Vec2::Y };
    let center = dir.perp() * range(&mut rng, -24.0, -6.0);
    let height = if cliff {
        range(&mut rng, 6.0, 28.0)
    } else {
        range(&mut rng, 1.0, 2.5)
    };
    let width = if cliff {
        range(&mut rng, 2.0, 5.0)
    } else {
        range(&mut rng, 14.0, 22.0)
    };
    let profile = Profile::new(
        [
            (-100.0, height),
            (-width, height),
            (0.0, 0.0),
            (24.0, -4.0),
            (100.0, -4.0),
        ],
        false,
    );
    let curve = varied_path(center - dir * 60.0, center + dir * 60.0, 8.0, seed, false);
    LandscapeConfig {
        base: BasePlane::flat(water),
        water_level: Some(water),
        features: vec![TerrainFeature::Step(StepFeature { curve, profile })],
        noise: rocky(LandscapePreset::Shore, seed, (0.32, 0.65), (0.055, 0.10)),
        ..default_config()
    }
}

/// Наклонная (горная) река: вода заметно падает вдоль русла, дно
/// треугольное/трапециевидное; ось наклона и стороны карты — случайные.
fn sloping_river(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::SlopingRiver, seed);
    let g = range(&mut rng, 0.06, 0.32);
    let use_x = rng.random::<bool>();
    let sign = if rng.random::<bool>() { 1.0 } else { -1.0 };
    let (gx, gy) = if use_x {
        (g * sign, 0.0)
    } else {
        (0.0, g * sign)
    };
    let half = 50.0;
    let base = BasePlane { z0: 16.0, gx, gy };
    // Исток — на высоком краю, устье — на низком (вдоль оси наклона).
    let (start, end) = if use_x {
        (
            Vec2::new(sign * half, range(&mut rng, -20.0, 20.0)),
            Vec2::new(-sign * half, range(&mut rng, -20.0, 20.0)),
        )
    } else {
        (
            Vec2::new(range(&mut rng, -20.0, 20.0), sign * half),
            Vec2::new(range(&mut rng, -20.0, 20.0), -sign * half),
        )
    };
    let start_w = base.height(start) - range(&mut rng, 1.0, 2.0);
    let end_w = base.height(end) - range(&mut rng, 1.0, 2.0);
    let half_width = range(&mut rng, 5.5, 8.0);
    let width_spread = range(&mut rng, 1.0, 1.5);

    let channel = TerrainFeature::Channel(ChannelFeature {
        curve: varied_path(
            start,
            end,
            range(&mut rng, 9.0, 14.0),
            seed.with_label("наклонная-ось"),
            false,
        ),
        half_width,
        width_nodes: width_nodes(&mut rng, half_width, width_spread, 4.0),
        // Берега — сама наклонная равнина, отдельный пандус не нужен.
        bank: 0.0,
        bank_top: 0.0,
        depth: range(&mut rng, 2.0, 3.0),
        wet: true,
        water: Longitudinal::Linear {
            start: start_w,
            end: end_w,
        },
    });

    LandscapeConfig {
        seed,
        base,
        features: vec![channel],
        noise: rocky(
            LandscapePreset::SlopingRiver,
            seed,
            (0.5, 1.2),
            (0.07, 0.14),
        ),
        ..default_config()
    }
}

/// Водопады: русло с одним или несколькими каскадами (вертикальными обрывами
/// уровня воды), от любой грани к любой; по бокам — сухие склоны с точками.
fn waterfalls(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::Waterfalls, seed);
    let (start, end) = random_span(&mut rng, 60.0);
    let base_h = range(&mut rng, 9.5, 12.5);
    let w_top = range(&mut rng, 6.5, 9.5).min(base_h - 0.5);
    let drop1 = range(&mut rng, 3.0, 13.0);
    let second = rng.random::<f32>() < 0.7;
    let drop2 = if second {
        range(&mut rng, 2.0, 4.0)
    } else {
        0.0
    };

    // Узлы продольного профиля: плато → обрыв → бассейн → (обрыв) → спуск.
    let mut nodes: Vec<Vec2> = vec![
        Vec2::new(0.00, w_top),
        Vec2::new(0.34, w_top - 1.0),
        Vec2::new(0.42, w_top - 1.0),           // край уступа
        Vec2::new(0.4201, w_top - 1.0 - drop1), // вертикальный обрыв
        Vec2::new(0.55, w_top - 1.0 - drop1),
    ];
    if second {
        let base_w = w_top - 1.0 - drop1;
        nodes.push(Vec2::new(0.62, base_w - 1.0));
        nodes.push(Vec2::new(0.6201, base_w - 1.0 - drop2));
        nodes.push(Vec2::new(0.80, base_w - 1.0 - drop2));
        nodes.push(Vec2::new(1.00, base_w - 1.0 - drop2 - 0.5));
    } else {
        nodes.push(Vec2::new(0.78, w_top - 1.0 - drop1 - 1.0));
        nodes.push(Vec2::new(1.00, w_top - 1.0 - drop1 - 1.5));
    }

    let half_width = range(&mut rng, 6.5, 9.0);
    let channel = TerrainFeature::Channel(ChannelFeature {
        curve: varied_path(
            start,
            end,
            range(&mut rng, 7.0, 11.0),
            seed.with_label("водопад-ось"),
            false,
        ),
        half_width,
        width_nodes: width_nodes(
            &mut seed.with_label("waterfall-width").rng(),
            half_width,
            1.0,
            6.5,
        ),
        bank: range(&mut rng, 8.0, 12.0),
        bank_top: base_h + range(&mut rng, 2.0, 3.0),
        depth: range(&mut rng, 1.8, 2.8),
        wet: true,
        water: Longitudinal::Nodes(nodes),
    });

    LandscapeConfig {
        seed,
        base: BasePlane::flat(base_h),
        features: vec![channel],
        noise: rocky(LandscapePreset::Waterfalls, seed, (0.5, 1.2), (0.07, 0.14)),
        ..default_config()
    }
}

/// Одна или две широкие гряды разной высоты, направления и кривизны.
fn hills(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::Hills, seed);
    let count = rng.random_range(1..=2);
    let mut features = Vec::with_capacity(count);
    for k in 0..count {
        features.push(TerrainFeature::Step(StepFeature {
            curve: seam_through(
                Vec2::new(range(&mut rng, -28.0, 28.0), range(&mut rng, -28.0, 28.0)),
                range(&mut rng, 0.0, std::f32::consts::PI),
                range(&mut rng, 9.0, 16.0),
                seed.with_label("холм-гребень").child(k as u64),
            ),
            profile: Profile::dip(-range(&mut rng, 2.5, 6.0), range(&mut rng, 70.0, 120.0)),
        }));
    }
    LandscapeConfig {
        seed,
        base: BasePlane::flat(range(&mut rng, 2.0, 5.0)),
        features,
        noise: rocky(LandscapePreset::Hills, seed, (0.2, 0.45), (0.02, 0.04)),
        ..default_config()
    }
}

/// Ровная пустыня: плоская песчаная равнина с очень слабым шумом.
fn desert(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::Desert, seed);
    LandscapeConfig {
        seed,
        base: BasePlane::flat(range(&mut rng, 2.0, 5.0)),
        noise: rocky(LandscapePreset::Desert, seed, (0.10, 0.15), (0.04, 0.08)),
        ..default_config()
    }
}

/// Песчаные дюны: параллельные асимметричные гряды поперёк случайной оси.
/// Длинный наветренный склон поднимается на 15 м, короткий подветренный
/// спускается обратно за 7 м; высота каждого гребня слегка варьируется.
fn dunes(seed: Seed) -> LandscapeConfig {
    let mut rng = rng_for(LandscapePreset::Dunes, seed);
    let axis = Vec2::from_angle(rng.random_range(0.0..std::f32::consts::TAU)) * 90.0;
    let mut nodes = Vec::new();
    for i in -4..=4 {
        let foot = i as f32 * 22.0;
        nodes.push((foot, 0.0));
        nodes.push((foot + 15.0, rng.random_range(2.0..4.0)));
    }
    let feature = TerrainFeature::Step(StepFeature {
        curve: varied_path(-axis, axis, 6.0, seed.with_label("дюны-ось"), true),
        profile: Profile::new(nodes, true),
    });
    LandscapeConfig {
        seed,
        base: BasePlane::flat(range(&mut rng, 2.0, 5.0)),
        features: vec![feature],
        noise: rocky(LandscapePreset::Dunes, seed, (0.12, 0.18), (0.04, 0.08)),
        ..default_config()
    }
}

/// Почти прямое широкое русло с берегами по обе стороны карты.
fn wide_river(seed: Seed, sloping: bool) -> LandscapeConfig {
    let mut rng = seed.with_label("wide-river").rng();
    let axis = if rng.random() { Vec2::X } else { Vec2::Y };
    let dir = if rng.random() { axis } else { -axis };
    let across = dir.perp();
    let start = -dir * 55.0 + across * range(&mut rng, -2.5, 2.5);
    let end = dir * 55.0 + across * range(&mut rng, -2.5, 2.5);
    let grade = if sloping {
        range(&mut rng, 0.03, 0.13)
    } else {
        0.0
    };
    let base = BasePlane {
        z0: 12.0,
        gx: -dir.x * grade,
        gy: -dir.y * grade,
    };
    let water = if sloping {
        Longitudinal::Linear {
            start: base.height(start) - 2.5,
            end: base.height(end) - 2.5,
        }
    } else {
        Longitudinal::Flat { water: 9.5 }
    };
    let half_width = range(&mut rng, 36.5, 43.5);
    let channel = ChannelFeature {
        curve: winding_path(start, end, 2.0, rng.random_range(0..=2), 16, seed),
        half_width,
        width_nodes: width_nodes(&mut rng, half_width, 1.4, 35.0),
        bank: 5.0,
        bank_top: 15.0 + 55.0 * grade,
        depth: range(&mut rng, 2.5, 4.4),
        wet: true,
        water,
    };
    LandscapeConfig {
        base,
        features: vec![TerrainFeature::Channel(channel)],
        ..default_config()
    }
}

/// Уклон основания и профиль воды согласованы по направлению течения.
fn mountain_water(seed: Seed, mountain: bool) -> LandscapeConfig {
    let mut rng = seed.with_label("mountain-water").rng();
    let grade = if mountain {
        range(&mut rng, 0.15, 0.39)
    } else {
        range(&mut rng, 0.06, 0.23)
    };
    let dir = Vec2::from_angle(range(&mut rng, 0.0, std::f32::consts::TAU));
    let base = BasePlane {
        z0: 25.0,
        gx: -dir.x * grade,
        gy: -dir.y * grade,
    };
    let reach = 53.0 / dir.abs().max_element();
    let start = -dir * reach;
    let end = dir * reach;
    let bends = if mountain {
        rng.random_range(3..=5)
    } else {
        rng.random_range(0..=3)
    };
    let curve = winding_path(
        start,
        end,
        if mountain { 14.0 } else { 7.0 },
        bends,
        16,
        seed,
    );
    let start_h = base.height(start) - 4.5;
    let end_h = base.height(end) - 4.5;
    let water = if mountain && rng.random_bool(0.5) {
        Longitudinal::Linear {
            start: start_h,
            end: end_h,
        }
    } else {
        let t = range(&mut rng, 0.35, 0.65);
        let lip = start_h + (end_h - start_h) * t;
        let drop = range(&mut rng, 3.0, 10.0);
        Longitudinal::Nodes(vec![
            Vec2::new(0.0, start_h),
            Vec2::new(t, lip),
            Vec2::new(t + 0.0001, lip - drop),
            Vec2::new(1.0, end_h - drop),
        ])
    };
    let half_width = range(&mut rng, 4.8, 7.8);
    let channel = ChannelFeature {
        curve,
        half_width,
        width_nodes: width_nodes(&mut rng, half_width, 0.8, 4.0),
        bank: 9.0,
        bank_top: base.height(start) + 2.0,
        depth: 2.4,
        wet: true,
        water,
    };
    LandscapeConfig {
        base,
        features: vec![TerrainFeature::Channel(channel)],
        noise: rocky(
            LandscapePreset::MountainStream,
            seed,
            (0.8, 2.0),
            (0.08, 0.15),
        ),
        ..default_config()
    }
}

/// Профиль замкнутого контура. Отрицательные расстояния лежат внутри.
fn enclosed(preset: LandscapePreset, seed: Seed) -> LandscapeConfig {
    use LandscapePreset::*;
    let mut rng = rng_for(preset, seed);
    let center = Vec2::new(range(&mut rng, -6.0, 6.0), range(&mut rng, -6.0, 6.0));
    let r = range(&mut rng, 26.0, 35.0);
    let h = range(&mut rng, 10.0, 27.0);
    let (center, rx, ry, profile) = match preset {
        Island => (
            center,
            range(&mut rng, 17.0, 22.0),
            range(&mut rng, 16.0, 21.0),
            Profile::new(
                [
                    (-100.0, 4.0),
                    (-7.0, 4.0),
                    (0.0, 0.0),
                    (10.0, -5.0),
                    (100.0, -5.0),
                ],
                true,
            ),
        ),
        GlacierTongue => (
            Vec2::new(center.x, 53.0),
            range(&mut rng, 19.0, 32.0),
            range(&mut rng, 59.0, 85.0),
            Profile::new(
                [
                    (-100.0, h),
                    (-15.0, h),
                    (-3.0, h * 0.65),
                    (0.0, 0.0),
                    (7.0, -7.0),
                    (100.0, -7.0),
                ],
                false,
            ),
        ),
        Quarry => {
            let mut nodes = vec![(-100.0, -h)];
            for i in 0..3 {
                let d = -18.0 + 8.0 * i as f32;
                nodes.push((d, h * (i as f32 / 3.0 - 1.0)));
                nodes.push((d + 3.0, h * ((i + 1) as f32 / 3.0 - 1.0)));
            }
            nodes.push((100.0, 0.0));
            (center, r, r * 0.9, Profile::new(nodes, false))
        }
        Plateau => (
            center,
            r,
            r * 0.85,
            Profile::step_flat(-h, range(&mut rng, 5.0, 11.0), true),
        ),
        _ => unreachable!(),
    };
    let contour = warped_contour(center, rx, ry, 0.22, 80, seed);
    let (z0, water_level, amp) = match preset {
        Island => (0.0, Some(0.0), 0.18),
        GlacierTongue => (0.0, Some(0.0), 1.6),
        _ => (h + 3.0, None, 0.8),
    };
    LandscapeConfig {
        base: BasePlane::flat(z0),
        water_level,
        features: vec![TerrainFeature::Step(StepFeature {
            curve: Curve::new_closed(contour),
            profile,
        })],
        noise: rocky(preset, seed, (amp * 0.7, amp), (0.06, 0.13)),
        ..default_config()
    }
}

fn highlands(preset: LandscapePreset, seed: Seed) -> LandscapeConfig {
    use LandscapePreset::*;
    let mut rng = rng_for(preset, seed);
    let angle = range(&mut rng, 0.0, std::f32::consts::PI);
    let h = range(&mut rng, 14.0, 32.0);
    let mut cfg = default_config();
    let (amp, freq) = match preset {
        Sea => {
            cfg.base = BasePlane::flat(-range(&mut rng, 4.0, 15.0));
            cfg.water_level = Some(0.0);
            ((0.8, 2.0), (0.025, 0.06))
        }
        RockyPlain => ((1.2, 2.7), (0.12, 0.22)),
        Snowfield => ((0.7, 2.5), (0.015, 0.033)),
        Glacier => {
            let grade = range(&mut rng, 0.06, 0.26);
            cfg.base = BasePlane {
                z0: 18.0,
                gx: grade * angle.cos(),
                gy: grade * angle.sin(),
            };
            for i in 0..4 {
                let center = Vec2::from_angle(angle) * (i as f32 * 20.0 - 30.0);
                cfg.features.push(TerrainFeature::Step(StepFeature {
                    curve: seam_through(
                        center,
                        angle + std::f32::consts::FRAC_PI_2,
                        5.0,
                        seed.child(i),
                    ),
                    profile: Profile::dip(range(&mut rng, 1.5, 5.5), range(&mut rng, 2.5, 6.0)),
                }));
            }
            ((0.5, 1.3), (0.05, 0.09))
        }
        Rocks => {
            // Одна широкая гряда задаёт крупный рельеф, мелкий шум — каменистость.
            let center = Vec2::new(range(&mut rng, -19.0, 19.0), range(&mut rng, -19.0, 19.0));
            cfg.features.push(TerrainFeature::Step(StepFeature {
                curve: seam_through(center, angle, 9.0, seed.child(0)),
                profile: Profile::dip(-range(&mut rng, 18.0, 40.0), range(&mut rng, 125.0, 165.0)),
            }));
            ((1.6, 3.6), (0.09, 0.16))
        }
        Ridge => {
            cfg.features.push(TerrainFeature::Step(StepFeature {
                curve: seam_through(Vec2::ZERO, angle, 9.0, seed.child(0)),
                profile: Profile::dip(-h, range(&mut rng, 20.0, 38.0)),
            }));
            ((1.6, 3.6), (0.09, 0.16))
        }
        Saddle => {
            // Два пересекающихся профиля с кривизной разного знака.
            for (direction, depth) in [(angle, -h), (angle + std::f32::consts::FRAC_PI_2, h * 0.7)]
            {
                let d = Vec2::from_angle(direction) * 80.0;
                cfg.features.push(TerrainFeature::Step(StepFeature {
                    curve: super::curve::straight(-d, d),
                    profile: Profile::dip(depth, 90.0),
                }));
            }
            ((1.6, 3.6), (0.09, 0.16))
        }
        _ => unreachable!(),
    };
    cfg.noise = rocky(preset, seed, amp, freq);
    cfg
}

/// Базовая конфигурация по умолчанию (остальные поля заполняются в пресетах).
fn default_config() -> LandscapeConfig {
    LandscapeConfig {
        seed: Seed::default(),
        label: String::new(),
        material: GroundMaterial::Earth,
        size_m: 100.0,
        resolution: 0.5,
        base: BasePlane::flat(4.0),
        water_level: None,
        features: Vec::new(),
        noise: TerrainNoise {
            octaves: 6,
            frequency: 0.05,
            lacunarity: 2.0,
            persistence: 0.5,
            amplitude: 0.4,
        },
        point_jitter: 0.03,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rocks_have_broader_higher_relief_than_hills() {
        for seed in 0..64 {
            let rocks = resolve(LandscapePreset::Rocks, Seed::new(seed));
            let hills = resolve(LandscapePreset::Hills, Seed::new(seed));
            let [TerrainFeature::Step(rock)] = rocks.features.as_slice() else {
                panic!("expected a single rock massif");
            };
            assert!(rocks.noise.amplitude > hills.noise.amplitude);
            for feature in &hills.features {
                let TerrainFeature::Step(hill) = feature else {
                    panic!("expected a hill")
                };
                assert!(rock.profile.eval(0.0) > hill.profile.eval(0.0));
                // На расстоянии 60 м от оси холм уже закончился, скала ещё нет.
                assert_eq!(hill.profile.eval(60.0), 0.0);
                assert!(rock.profile.eval(60.0) > 0.0);
            }
        }
    }

    #[test]
    fn resolve_is_deterministic() {
        for preset in LandscapePreset::ALL {
            for seed in 0..4u64 {
                let a = resolve(preset, Seed::new(seed));
                let b = resolve(preset, Seed::new(seed));
                assert_eq!(a.features, b.features, "{preset:?}");
                assert_eq!(a.base, b.base, "{preset:?}");
                assert_eq!(a.noise, b.noise, "{preset:?}");
            }
        }
    }

    #[test]
    fn water_presets_have_water_level() {
        for p in [LandscapePreset::Pond, LandscapePreset::Shore] {
            let c = resolve(p, Seed::new(1));
            assert!(c.water_level.is_some(), "{p:?}");
        }
        for p in [
            LandscapePreset::Plain,
            LandscapePreset::Slope,
            LandscapePreset::PlainSlope,
            LandscapePreset::MultiLevel,
            LandscapePreset::CanyonLedge,
            LandscapePreset::Desert,
            LandscapePreset::Dunes,
        ] {
            let c = resolve(p, Seed::new(1));
            assert!(c.water_level.is_none(), "{p:?}");
        }
    }

    #[test]
    fn every_preset_generates_without_panic_and_finite() {
        for preset in LandscapePreset::ALL {
            let cfg = resolve(preset, Seed::new(42));
            assert!(cfg.size_m > 0.0);
            assert!(cfg.resolution > 0.0);
        }
    }

    #[test]
    fn channels_are_smooth_wide_and_varied() {
        // У русел широкое дно без «борозд» (гладкий профиль bed>=1),
        // переменная полуширина, а у рек/ущелья — сухие берега (bank_top).
        for preset in [
            LandscapePreset::Gorge,
            LandscapePreset::River,
            LandscapePreset::SlopingRiver,
            LandscapePreset::Waterfalls,
        ] {
            let cfg = resolve(preset, Seed::new(5));
            let channel = cfg.features.iter().find_map(|f| match f {
                TerrainFeature::Channel(c) => Some(c),
                _ => None,
            });
            let c = channel.expect("пресет должен содержать русло");
            assert!(c.half_width >= 3.0, "{preset:?}: русло толще");
            let nodes = c.width_nodes.as_ref().expect("переменная ширина русла");
            assert!(nodes.iter().all(|node| node.y > 0.0));
            assert!(nodes.iter().any(|node| node.y != nodes[0].y), "{preset:?}");
            if preset == LandscapePreset::Waterfalls {
                assert!(
                    nodes
                        .iter()
                        .all(|node| node.y >= 6.5 && (node.y - c.half_width).abs() <= 1.0)
                );
            }
        }
    }

    #[test]
    fn gorge_has_wider_banks_and_deeper_bed() {
        for seed in 0..24 {
            let config = resolve(LandscapePreset::Gorge, Seed::new(seed));
            let [TerrainFeature::Channel(channel)] = config.features.as_slice() else {
                panic!("пресет ущелья должен содержать одно русло");
            };
            assert!((7.5..=12.0).contains(&channel.half_width));
            assert!((9.0..=15.0).contains(&channel.bank));
            assert!((7.5..=10.5).contains(&channel.depth));
            let nodes = channel.width_nodes.as_ref().unwrap();
            assert!(nodes.iter().all(|node| node.y >= 3.75));
        }

        let saved = include_str!("../../../../presets/landscapes/dry/gorge/config.ron");
        let resolved = resolve(LandscapePreset::Gorge, Seed::new(0));
        let saved: LandscapeConfig = ron::from_str(saved).unwrap();
        assert_eq!(
            ron::to_string(&saved).unwrap(),
            ron::to_string(&resolved).unwrap()
        );
    }

    #[test]
    fn lines_range_from_straight_to_curved() {
        let mut straight = false;
        let mut winding = false;
        for seed in 0..64 {
            let curve = seam_through(Vec2::ZERO, 0.0, 15.0, Seed::new(seed));
            let bend = curve.points.iter().map(|p| p.y.abs()).fold(0.0, f32::max);
            assert!(bend > 0.1);
            straight |= bend < 0.7;
            winding |= bend > 5.0;
        }
        assert!(straight && winding);
    }

    #[test]
    fn rivers_keep_wide_channels_and_reach_map_edges() {
        for preset in [
            LandscapePreset::River,
            LandscapePreset::SlopingRiver,
            LandscapePreset::Waterfalls,
        ] {
            for seed in 0..24 {
                let cfg = resolve(preset, Seed::new(seed));
                let TerrainFeature::Channel(channel) = &cfg.features[0] else {
                    panic!("нет русла")
                };
                for i in 0..=100 {
                    assert!(
                        channel.width_at(i as f32 / 100.0) >= 4.0,
                        "{preset:?}, seed {seed}"
                    );
                }
                for t in [0.42, 0.62] {
                    let p = channel.curve.point_at(t);
                    assert!(
                        p.abs().max_element() < 50.0,
                        "{preset:?}, seed {seed}: каскад вне карты"
                    );
                }
                for p in [
                    channel.curve.points[0],
                    *channel.curve.points.last().unwrap(),
                ] {
                    assert!(p.x.abs().max(p.y.abs()) >= 50.0);
                }
            }
        }
    }

    #[test]
    fn hills_are_in_the_preset_cycle_and_parser() {
        assert_eq!(
            LandscapePreset::from_name("hills"),
            Some(LandscapePreset::Hills)
        );
        assert_eq!(LandscapePreset::Hills.next(), LandscapePreset::Desert);
        assert_eq!(LandscapePreset::Waterfalls.next(), LandscapePreset::Hills);
        assert_eq!(LandscapePreset::Island.next(), LandscapePreset::Plain);
        assert!((1..=2).contains(&resolve(LandscapePreset::Hills, Seed::new(3)).features.len()));
    }

    #[test]
    fn desert_and_dunes_are_resolvable_dry_presets() {
        assert_eq!(
            LandscapePreset::from_kind("desert"),
            Some(LandscapePreset::Desert)
        );
        assert_eq!(
            LandscapePreset::from_kind("dunes"),
            Some(LandscapePreset::Dunes)
        );
        assert_eq!(
            LandscapePreset::from_name("пустыня"),
            Some(LandscapePreset::Desert)
        );
        assert_eq!(
            LandscapePreset::from_name("дюны"),
            Some(LandscapePreset::Dunes)
        );
        assert_eq!(LandscapePreset::Desert.kind(), "desert");
        assert_eq!(LandscapePreset::Dunes.kind(), "dunes");

        let desert = resolve(LandscapePreset::Desert, Seed::new(17));
        assert!(desert.water_level.is_none());
        assert!(desert.features.is_empty());
        assert!(desert.noise.amplitude <= 0.15);

        let dunes = resolve(LandscapePreset::Dunes, Seed::new(17));
        assert!(dunes.water_level.is_none());
        assert_eq!(dunes.features.len(), 1);
    }
}
