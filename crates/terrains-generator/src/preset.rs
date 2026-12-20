//! Data-driven composition of existing generator presets. Legacy single ids remain valid.
use crate::sources::PresetSource;
use generation_core::Seed;
use landscapes_generator::LandscapePreset;
use serde::{Deserialize, Serialize};
use std::path::Path;

macro_rules! terrain_presets {
    ($( $variant:ident => ($id:literal, $label:literal, $landscape:ident, $category:literal) ),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum TerrainPreset { $($variant,)+ Custom }
        impl TerrainPreset {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];
            pub const fn name(self) -> &'static str { match self { $(Self::$variant => $id,)+ Self::Custom => "custom" } }
            pub const fn label(self) -> &'static str { match self { $(Self::$variant => $label,)+ Self::Custom => "Пользовательская территория" } }
            pub const fn landscape(self) -> LandscapePreset { match self { $(Self::$variant => LandscapePreset::$landscape,)+ Self::Custom => LandscapePreset::Plain } }
            pub const fn category(self) -> &'static str { match self { $(Self::$variant => $category,)+ Self::Custom => "nature/dry" } }
            pub fn from_name(name: &str) -> Option<Self> {
                let lower = name.to_lowercase();
                Self::ALL.iter().copied().find(|p| p.name() == lower || p.label().to_lowercase() == lower)
                    .or_else(|| match lower.as_str() {
                        "slope" | "склон" => Some(Self::HillSlope), "terraces" | "террасы" => Some(Self::TerracedSlope),
                        "forest-slope" | "forest-terraces" => Some(Self::Forest),
                        "conifer-slope" | "conifer-terraces" => Some(Self::ConiferForest),
                        "woodland-slope" | "woodland-terraces" => Some(Self::Woodland),
                        "река" => Some(Self::WideRiver), "речка" => Some(Self::River), "shore" | "побережье" => Some(Self::Coast),
                        "town" | "городок" => Some(Self::ApartmentCity),
                        "село" => Some(Self::Village), "избушка" => Some(Self::ForestCabin),
                        "поле" => Some(Self::Field), "лес" => Some(Self::Forest), "пруд" => Some(Self::Pond), "водопад" => Some(Self::Waterfall),
                        "наклонная-речка" => Some(Self::SlopingRiver), _ => None,
                    })
            }
        }
    }
}

terrain_presets! {
    Hills => ("hills", "Холмы", Hills, "nature/dry"),
    Meadows => ("hilly-meadow", "Холмистый луг", Hills, "nature/dry"),
    BirchGrove => ("birch-grove", "Березняк", Plain, "nature/dry"),
    PoplarGrove => ("poplar-grove", "Тополиная роща", Plain, "nature/dry"),
    Savanna => ("savanna", "Саванна", Plain, "nature/dry"),
    Steppe => ("steppe", "Степь", Plain, "nature/dry"),
    RockyDesert => ("rocky-desert", "Каменистая пустыня", RockyPlain, "nature/dry"),
    Canyon => ("canyon", "Пустынный каньон", CanyonLedge, "nature/dry"),
    DryGorge => ("dry-gorge", "Сухое ущелье", Gorge, "nature/dry"),
    WetGorge => ("wet-gorge", "Зелёное ущелье с рекой", WetGorge, "nature/water"),
    WheatField => ("wheat-field", "Пшеничное поле", Plain, "anthropogenic"),
    Park => ("park", "Парк", Plain, "anthropogenic"),
    LandmarkPark => ("landmark-park", "Парк с ротондой, пагодой или башней", Plain, "anthropogenic"),
    ChurchSquare => ("church-square", "Площадь с церковью", Plain, "anthropogenic"),
    Industrial => ("industrial-zone", "Промзона", Plain, "anthropogenic"),
    CoastalVillage => ("coastal-village", "Прибрежная деревня", Shore, "anthropogenic"),
    Lighthouse => ("lighthouse", "Маяк на берегу", Shore, "anthropogenic"),
    IslandLighthouse => ("island-lighthouse", "Маяк на островке", Island, "anthropogenic"),
    WideRiver => ("wide-river", "Широкая река", WideRiver, "nature/water"),
    SlopingWideRiver => ("sloping-wide-river", "Наклонная широкая река", SlopingWideRiver, "nature/water"),
    MountainStream => ("mountain-stream", "Горная речка", MountainStream, "nature/water"),
    SlopingWaterfall => ("sloping-waterfall", "Водопад на склоне", SlopingWaterfalls, "nature/water"),
    Sea => ("sea", "Море", Sea, "nature/water"),
    Ridge => ("ridge", "Скалистый гребень", Ridge, "nature/dry"),
    CliffCoast => ("cliff-coast", "Обрывистый берег", CliffCoast, "nature/water"),
    Quarry => ("quarry", "Карьер", Quarry, "anthropogenic"),
    RockyPlain => ("rocky-plain", "Каменистая равнина", RockyPlain, "nature/dry"),
    Rocks => ("rocks", "Скалы", Rocks, "nature/dry"),
    Saddle => ("saddle", "Седловая точка", Saddle, "nature/dry"),
    Plateau => ("plateau", "Плато со сторожевой башней", Plateau, "nature/dry"),
    Snowfield => ("snowfield", "Снежные пустоши", Snowfield, "nature/dry"),
    Glacier => ("glacier", "Ледник", Glacier, "nature/dry"),
    GlacierTongue => ("glacier-tongue", "Выступ ледника в море", GlacierTongue, "nature/water"),
    Desert => ("desert", "Ровная пустыня", Desert, "nature/dry"),
    Dunes => ("dunes", "Песчаные дюны", Dunes, "nature/dry"),
    SunflowerField => ("sunflower-field", "Подсолнечное поле", Plain, "anthropogenic"),
    CornField => ("corn-field", "Кукурузное поле", Plain, "anthropogenic"),
    OakGrove => ("oak-grove", "Дубрава", Plain, "nature/dry"),
    Oasis => ("oasis", "Оазис", Pond, "nature/water"),
    Airfield => ("airfield", "Аэродром с ангарами", Plain, "anthropogenic"),
    Field => ("field", "Поле с редкими деревьями", Plain, "nature/dry"),
    OpenField => ("open-field", "Открытое поле", Plain, "nature/dry"),
    Forest => ("forest", "Лиственный лес", Plain, "nature/dry"),
    ConiferForest => ("conifer-forest", "Хвойный лес", Plain, "nature/dry"),
    MixedForest => ("mixed-forest", "Смешанный лес", Plain, "nature/dry"),
    Woodland => ("woodland", "Редколесье", Plain, "nature/dry"),
    HillSlope => ("hill-slope", "Склон без деревьев", Slope, "nature/dry"),
    TerracedSlope => ("terraced-slope", "Террасы без деревьев", MultiLevel, "nature/dry"),
    River => ("river", "Речка с деревьями", River, "nature/water"),
    RiverOpen => ("river-open", "Речка без деревьев", River, "nature/water"),
    Pond => ("pond", "Пруд с деревьями", Pond, "nature/water"),
    PondOpen => ("pond-open", "Пруд без деревьев", Pond, "nature/water"),
    Coast => ("coast", "Берег реки или озера", Shore, "nature/water"),
    CoastOpen => ("coast-open", "Берег без деревьев", Shore, "nature/water"),
    Beach => ("beach", "Морской пляж", Shore, "nature/water"),
    SlopingRiver => ("sloping-river", "Наклонная речка", SlopingRiver, "nature/water"),
    Waterfall => ("waterfall", "Водопад с деревьями", Waterfalls, "nature/water"),
    WaterfallOpen => ("waterfall-open", "Водопад без деревьев", Waterfalls, "nature/water"),
    GarageCooperative => ("garage-cooperative", "Гаражный кооператив", Plain, "anthropogenic"),
    Farm => ("farm", "Ферма с хозяйственными постройками", Plain, "anthropogenic"),
    Village => ("village", "Деревня", Plain, "anthropogenic"),
    SkyscraperCity => ("skyscraper-city", "Город с небоскрёбами", Plain, "anthropogenic"),
    ApartmentCity => ("apartment-city", "Город с многоэтажками", Plain, "anthropogenic"),
    ResidentialCity => ("residential-city", "Город с частными домами", Plain, "anthropogenic"),
    ForestCabin => ("forest-cabin", "Лесная избушка", Plain, "nature/dry"),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Settlement {
    #[default]
    None,
    Village,
    Grid,
    Cabin,
    Airfield,
    Park,
    Coastal,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlacementSettings {
    pub settlement: Settlement,
    pub street_width: f32,
    pub setback: f32,
    pub tree_clearance: f32,
    pub plant_slope_deg: f32,
    pub cluster_probability: f32,
    pub cluster_radius: f32,
    pub clearing_radius: f32,
    pub waterfall_clearance: f32,
}
impl Default for PlacementSettings {
    fn default() -> Self {
        Self {
            settlement: Settlement::None,
            street_width: 6.0,
            setback: 2.5,
            tree_clearance: 0.6,
            plant_slope_deg: 35.0,
            cluster_probability: 0.78,
            cluster_radius: 17.0,
            clearing_radius: 0.0,
            waterfall_clearance: 4.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum GrassDensity {
    #[default]
    Legacy,
    None,
    Sparse,
    Medium,
    Dense,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GrassSettings {
    pub density: GrassDensity,
    pub variants_per_preset: usize,
    pub min_scale: f32,
    pub max_scale: f32,
    pub min_water_distance: f32,
}
impl Default for GrassSettings {
    fn default() -> Self {
        Self {
            density: GrassDensity::Legacy,
            variants_per_preset: 4,
            min_scale: 0.8,
            max_scale: 1.2,
            min_water_distance: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TerrainPresetData {
    #[serde(default)]
    pub seed: Seed,
    pub name: String,
    #[serde(default)]
    pub landscape_id: String,
    #[serde(default)]
    pub tree_id: String,
    #[serde(default)]
    pub bush_id: String,
    #[serde(default)]
    pub grass_id: String,
    #[serde(default)]
    pub building_id: String,
    #[serde(default)]
    pub landscape_sources: Vec<PresetSource>,
    #[serde(default)]
    pub tree_sources: Vec<PresetSource>,
    #[serde(default)]
    pub bush_sources: Vec<PresetSource>,
    #[serde(default)]
    pub grass_sources: Vec<PresetSource>,
    #[serde(default)]
    pub building_sources: Vec<PresetSource>,
    #[serde(default)]
    pub trees: usize,
    #[serde(default)]
    pub bushes: usize,
    #[serde(default)]
    pub grass: usize,
    #[serde(default)]
    pub buildings: usize,
    /// Exact target range, before rejection of unsuitable positions.
    #[serde(default)]
    pub tree_count_range: Option<(usize, usize)>,
    #[serde(default = "default_max_slope")]
    pub max_slope_deg: f32,
    #[serde(default)]
    pub placement: PlacementSettings,
    #[serde(default)]
    pub grass_settings: GrassSettings,
    #[serde(default)]
    pub sandy_ground: bool,
    /// Demo landscapes are baked archetypes; false preserves a custom file verbatim.
    #[serde(default = "default_true")]
    pub regenerate_landscape: bool,
}
const fn default_max_slope() -> f32 {
    10.0
}
const fn default_true() -> bool {
    true
}

impl TerrainPreset {
    /// Совместимость с прежним названием пресета многоэтажек.
    #[allow(non_upper_case_globals)]
    pub const Town: Self = Self::ApartmentCity;

    pub fn amounts(self) -> (usize, usize, usize, usize) {
        let data = TerrainPresetData::from_preset(self);
        (data.trees, data.bushes, data.grass, data.buildings)
    }
}

impl TerrainPresetData {
    pub fn from_preset(preset: TerrainPreset) -> Self {
        Self::from_preset_with(preset, None)
    }
    pub fn from_preset_with(preset: TerrainPreset, root: Option<&Path>) -> Self {
        use TerrainPreset::*;
        let mut data = Self {
            seed: Seed::default(),
            name: preset.name().into(),
            landscape_id: preset.landscape().kind().into(),
            tree_id: "deciduous-tree".into(),
            bush_id: "bush".into(),
            grass_id: "tall-grass".into(),
            building_id: String::new(),
            landscape_sources: Vec::new(),
            tree_sources: Vec::new(),
            bush_sources: Vec::new(),
            grass_sources: Vec::new(),
            building_sources: Vec::new(),
            trees: 16,
            bushes: 12,
            grass: 600,
            buildings: 0,
            tree_count_range: None,
            max_slope_deg: 10.0,
            placement: PlacementSettings::default(),
            grass_settings: GrassSettings {
                density: GrassDensity::Medium,
                ..Default::default()
            },
            sandy_ground: preset == Beach,
            regenerate_landscape: true,
        };
        let ids = |items: &[&str]| {
            items
                .iter()
                .map(|id| PresetSource::preset(id))
                .collect::<Vec<_>>()
        };
        match preset {
            Desert | Dunes | RockyDesert | DryGorge | Canyon => {
                data.sandy_ground = matches!(preset, Desert | Dunes);
                data.trees = 5;
                data.bushes = 12;
                data.tree_sources = ids(&["cactus-large", "yucca"]);
                data.bush_sources = ids(&["agave", "cactus-small"]);
                data.grass = 0;
                data.grass_settings.density = GrassDensity::None;
            }
            SunflowerField | CornField | WheatField => {
                data.trees = 0;
                data.bushes = 0;
                data.grass_id = match preset {
                    SunflowerField => "sunflower",
                    WheatField => "wheat",
                    _ => "corn",
                }
                .into();
                data.grass = if preset == WheatField { 7000 } else { 1800 };
                data.grass_settings.density = GrassDensity::Legacy;
            }
            OakGrove => {
                data.trees = 32;
                data.tree_id = "oak".into();
                data.placement.tree_clearance = 1.5;
            }
            Airfield => {
                data.trees = 0;
                data.bushes = 0;
                data.buildings = 3;
                data.building_id = "hangar".into();
                data.placement.settlement = Settlement::Airfield;
                data.placement.setback = 1.0;
                data.grass_settings.density = GrassDensity::Sparse;
            }
            Field => {
                data.trees = 2;
                data.tree_count_range = Some((1, 3));
                data.bushes = 4;
            }
            OpenField => {
                data.trees = 0;
                data.bushes = 3;
            }
            Forest | ConiferForest | ForestCabin => {
                data.trees = 40;
                data.bushes = 24;
                data.grass_settings.density = GrassDensity::Dense;
                data.grass_sources = ids(&["tall-grass"]);
            }
            MixedForest => {
                data.trees = 34;
                data.bushes = 20;
                data.placement.tree_clearance = 1.0;
                data.tree_sources = ids(&["deciduous-tree", "pine", "oak", "birch", "poplar"]);
                data.grass_settings.density = GrassDensity::Dense;
            }
            Woodland => {
                data.trees = 10;
                data.placement.tree_clearance = 6.0;
                data.placement.cluster_probability = 0.35;
                data.tree_sources = ids(&["deciduous-tree", "pine", "oak", "birch", "poplar"]);
            }
            HillSlope | TerracedSlope => {
                data.trees = 0;
                data.bushes = 5;
            }
            GarageCooperative => {
                data.trees = 0;
                data.bushes = 2;
                data.buildings = 24;
                data.building_id = "garage".into();
                data.placement.settlement = Settlement::Grid;
                data.placement.setback = 0.5;
                data.grass_settings.density = GrassDensity::Sparse;
            }
            Farm => {
                data.trees = 4;
                data.bushes = 6;
                data.buildings = 8;
                data.building_sources =
                    ids(&["barn", "silo", "water-tower", "well", "hangar", "garage"]);
                data.building_sources[0].weight = 3.0;
                data.placement.settlement = Settlement::Village;
                data.placement.setback = 3.0;
            }
            SkyscraperCity => {
                data.trees = 2;
                data.bushes = 4;
                data.buildings = 4;
                data.building_id = "skyscraper".into();
                data.placement.settlement = Settlement::Grid;
                data.placement.street_width = 8.0;
                data.placement.setback = 4.0;
                data.grass_settings.density = GrassDensity::Sparse;
            }
            ApartmentCity => {
                data.trees = 8;
                data.bushes = 12;
                data.buildings = 4;
                data.building_id = "apartment-block".into();
                data.building_sources = vec![
                    PresetSource::preset("apartment-block"),
                    PresetSource::preset("multi-entrance"),
                    PresetSource {
                        weight: 0.5,
                        ..PresetSource::preset("garage")
                    },
                ];
                data.placement.settlement = Settlement::Grid;
                data.grass_settings.density = GrassDensity::Sparse;
            }
            ResidentialCity | Village => {
                data.trees = if preset == Village { 16 } else { 10 };
                data.buildings = if preset == Village { 9 } else { 14 };
                data.building_id = "rectangular".into();
                data.building_sources =
                    ids(&["rectangular", "l-shaped", "annex", "cabin", "garage"]);
                if preset == Village {
                    data.building_sources
                        .extend(ids(&["barn", "well", "water-tower"]));
                }
                data.placement.settlement = if preset == Village {
                    Settlement::Village
                } else {
                    Settlement::Grid
                };
            }
            _ => {}
        }
        if preset == ForestCabin {
            data.buildings = 1;
            data.building_id = "cabin".into();
            data.placement.settlement = Settlement::Cabin;
            data.placement.clearing_radius = 15.0;
        }
        if preset == ConiferForest {
            data.tree_sources = if root.is_some() {
                vec![PresetSource::group("coniferous")]
            } else {
                ids(&["spruce", "fir", "pine"])
            };
        }
        if matches!(
            preset,
            ConiferForest | MixedForest | Woodland | HillSlope | TerracedSlope
        ) {
            data.bush_sources = ids(&["bush", "juniper"]);
        }
        if preset.category() == "nature/water" {
            let mut willow = PresetSource::preset("willow");
            willow.max_water_distance = Some(11.0);
            let mut deciduous = PresetSource::preset("deciduous-tree");
            deciduous.min_water_distance = 13.0;
            data.tree_sources = vec![willow, deciduous];
            data.grass_settings.min_water_distance = 2.0;
            data.bush_sources = vec![PresetSource {
                min_water_distance: 5.0,
                ..PresetSource::preset("bush")
            }];
            if matches!(preset, RiverOpen | PondOpen | CoastOpen | WaterfallOpen) {
                data.trees = 0;
            }
        }
        if preset == Oasis {
            data.sandy_ground = true;
            data.trees = 18;
            data.bushes = 5;
            data.tree_sources = ids(&["palm", "palm-coconuts"]);
            data.bush_sources = ids(&["bush"]);
            for source in data.tree_sources.iter_mut().chain(&mut data.bush_sources) {
                source.min_water_distance = 2.0;
                source.max_water_distance = Some(13.0);
            }
            data.grass_sources = ids(&["tall-grass"]);
            data.grass_sources[0].max_water_distance = Some(9.0);
            data.grass_settings.density = GrassDensity::Sparse;
        }
        if preset == Beach {
            data.trees = 16;
            data.bushes = 3;
            data.tree_sources = ids(&["palm", "palm-coconuts"]);
            for source in &mut data.tree_sources {
                source.min_water_distance = 7.0;
            }
            data.grass_settings.density = GrassDensity::Sparse;
            data.grass_settings.min_water_distance = 16.0;
        }
        // Выбор рельефа и состава растений независим от потока расстановки.
        if matches!(
            preset,
            Forest
                | ConiferForest
                | MixedForest
                | Woodland
                | OakGrove
                | BirchGrove
                | PoplarGrove
                | Field
                | OpenField
                | Savanna
                | Steppe
        ) {
            data.landscape_sources = ids(&["plain", "gentle-slope", "plain-slope", "multi-level"]);
        }
        if matches!(
            preset,
            Forest
                | ForestCabin
                | Village
                | ResidentialCity
                | ApartmentCity
                | Park
                | LandmarkPark
                | ChurchSquare
        ) {
            data.tree_sources = ids(&["deciduous-tree", "oak", "birch", "poplar"]);
        }
        match preset {
            Hills | Meadows => {
                data.trees = if preset == Hills { 12 } else { 2 };
                data.bushes = if preset == Hills { 8 } else { 3 };
                data.tree_sources = ids(&["birch", "oak", "pine"]);
                data.grass_sources = ids(&["yellow-green-grass", "tall-grass"]);
                if preset == Meadows {
                    data.grass_settings.density = GrassDensity::Dense;
                }
            }
            BirchGrove | PoplarGrove => {
                data.trees = 32;
                data.bushes = 6;
                data.tree_id = if preset == BirchGrove {
                    "birch"
                } else {
                    "poplar"
                }
                .into();
            }
            Savanna | Steppe => {
                data.trees = if preset == Savanna { 5 } else { 0 };
                data.tree_id = "baobab".into();
                data.bushes = if preset == Savanna { 8 } else { 2 };
                data.grass_sources = ids(&["yellow-grass", "yellow-green-grass"]);
                data.placement.cluster_probability = 0.15;
                data.placement.tree_clearance = 3.0;
            }
            Park | LandmarkPark | ChurchSquare => {
                let square = preset == ChurchSquare;
                data.trees = if square { 10 } else { 24 };
                data.bushes = if square { 4 } else { 18 };
                data.placement.settlement = Settlement::Park;
                data.placement.street_width = if square { 5.0 } else { 2.4 };
                data.placement.clearing_radius = if square { 18.0 } else { 10.0 };
                data.placement.setback = 0.5;
                if preset != Park {
                    data.buildings = 1;
                    data.building_sources = if square {
                        ids(&["church"])
                    } else {
                        ids(&["rotunda", "pagoda", "tower"])
                    };
                }
                if square {
                    data.grass_settings.density = GrassDensity::Sparse;
                }
            }
            Industrial => {
                data.trees = 2;
                data.bushes = 2;
                data.tree_id = "poplar".into();
                data.buildings = 12;
                data.building_sources = ids(&[
                    "hangar",
                    "garage",
                    "storage-tank",
                    "cistern",
                    "water-tower",
                    "silo",
                ]);
                data.placement.settlement = Settlement::Grid;
                data.placement.street_width = 8.0;
                data.placement.setback = 1.5;
                data.grass_settings.density = GrassDensity::Sparse;
            }
            CoastalVillage => {
                data.placement.settlement = Settlement::Coastal;
                data.placement.setback = 1.0;
                data.placement.street_width = 4.0;
                data.buildings = 8;
                data.building_sources = ids(&["bungalow", "cabin", "rectangular", "well"]);
                data.building_sources[0].weight = 4.0;
                data.tree_sources = ids(&["palm", "palm-coconuts"]);
                data.trees = 10;
                data.bushes = 6;
                data.sandy_ground = true;
                data.grass_settings.density = GrassDensity::Sparse;
            }
            Lighthouse | IslandLighthouse => {
                data.buildings = 1;
                let mut beacon = PresetSource::preset("lighthouse");
                beacon.max_water_distance = Some(if preset == Lighthouse { 18.0 } else { 30.0 });
                data.building_sources = vec![beacon];
                data.placement.setback = 0.8;
                if preset == IslandLighthouse {
                    data.placement.settlement = Settlement::Cabin;
                }
                data.trees = 0;
                data.bushes = 5;
                data.bush_id = "juniper".into();
                data.grass_settings.density = GrassDensity::Sparse;
            }
            Sea | Glacier | GlacierTongue | Snowfield => {
                data.trees = 0;
                data.bushes = 0;
                data.grass = 0;
                data.grass_settings.density = GrassDensity::None;
                data.tree_sources.clear();
                data.bush_sources.clear();
                data.tree_id.clear();
                data.bush_id.clear();
                data.grass_id.clear();
            }
            Quarry => {
                data.trees = 0;
                data.bushes = 3;
                data.buildings = 3;
                data.building_sources = ids(&["cistern", "hangar", "garage"]);
                data.grass_settings.density = GrassDensity::Sparse;
            }
            Ridge | Rocks | RockyPlain | CliffCoast | Saddle | Plateau | MountainStream
            | SlopingWaterfall => {
                data.trees = if preset == RockyPlain { 2 } else { 7 };
                data.bushes = 7;
                data.tree_sources = ids(&["fir", "pine", "spruce"]);
                data.bush_sources = ids(&["juniper"]);
                data.grass_id = "sparse-grass".into();
                data.grass_settings.density = GrassDensity::Sparse;
                if preset == Plateau {
                    data.buildings = 1;
                    data.building_id = "tower".into();
                    data.placement.settlement = Settlement::Cabin;
                }
            }
            WideRiver | SlopingWideRiver => {
                data.trees = 6;
                data.bushes = 4;
                data.tree_sources = ids(&["willow", "poplar"]);
                data.grass_settings.density = GrassDensity::Sparse;
            }
            WetGorge => {
                data.tree_sources = ids(&["willow", "birch", "pine"]);
                data.bush_sources = ids(&["bush", "juniper"]);
                data.grass_sources = ids(&["sparse-grass", "tall-grass"]);
            }
            _ => {}
        }
        data
    }
    pub fn with_seed(mut self, seed: Seed) -> Self {
        self.seed = seed;
        self
    }
    pub fn validate(&self) -> Result<(), String> {
        let p = &self.placement;
        let g = &self.grass_settings;
        if self.name.is_empty()
            || self.tree_count_range.is_some_and(|(min, max)| min > max)
            || !self.max_slope_deg.is_finite()
            || !(0.0..90.0).contains(&self.max_slope_deg)
            || !p.plant_slope_deg.is_finite()
            || !(0.0..90.0).contains(&p.plant_slope_deg)
            || [
                p.street_width,
                p.setback,
                p.tree_clearance,
                p.cluster_radius,
                p.clearing_radius,
                p.waterfall_clearance,
                g.min_water_distance,
            ]
            .iter()
            .any(|v| !v.is_finite() || *v < 0.0)
            || p.street_width <= 0.0
            || !p.cluster_probability.is_finite()
            || !(0.0..=1.0).contains(&p.cluster_probability)
            || !(1..=32).contains(&g.variants_per_preset)
            || !g.min_scale.is_finite()
            || !g.max_scale.is_finite()
            || g.min_scale <= 0.0
            || g.max_scale < g.min_scale
        {
            return Err(format!("Некорректные параметры территории '{}'", self.name));
        }
        Ok(())
    }
}
