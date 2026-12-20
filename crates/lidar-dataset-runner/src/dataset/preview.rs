//! Превью сцены: сжатая копия облака точек для просмотра в окне.
//!
//! Просмотр не должен тянуть наружу полный файл: сцена на четыреста пучков
//! травы и десяток зданий даёт сотни тысяч точек, а окно рисует их точками
//! радиусом в один пиксель. Поэтому точки прореживаются по сетке, координаты
//! округляются, а класс заменяется кодом из палитры.
//!
//! Прореживание детерминировано: точки берутся равномерным шагом по облаку,
//! поэтому один и тот же рецепт даёт одно и то же превью, а все классы
//! сохраняют свою долю. Сетка по объёму для этого не годится: сцена это
//! плоский рельеф 100 на 100 метров, и кубическая ячейка оставляла бы одну
//! точку на несколько метров, теряя почти всё облако.

use generation_core::PointCloud;
use serde::Serialize;

use super::recipe::Recipe;
use super::build::{BuiltScene, build_scene};
use super::stats::{BBox, SceneStats};

/// Сколько точек максимум отдаётся в превью.
pub const PREVIEW_MAX_POINTS: usize = 60_000;

/// Превью одной сцены.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenePreview {
    /// Индекс сцены.
    pub index: u32,
    /// Сид сцены.
    pub seed: u64,
    /// Система координат (`"z-up"`).
    pub frame: String,
    /// Границы облака.
    pub bbox: BBox,
    /// Точки: x, y, z и код класса, по четыре числа на точку.
    pub points: Vec<f32>,
    /// Коды классов, встречающиеся в превью.
    pub classes: Vec<u8>,
    /// Сколько точек в полном облаке.
    pub points_total: u64,
    /// Сколько точек попало в превью.
    pub points_shown: u64,
    /// Статистика сцены без имени файла и размеров.
    pub stats: SceneStats,
    /// Фактически выбранный рельеф и оси улиц для наложения на превью.
    pub landscape: String,
    pub roads: Vec<Vec<[f32; 3]>>,
    /// Строка сохраняет точность u64 в WebView.
    pub seed_text: String,
}

impl ScenePreview {
    /// Превью сжатой сцены, собранное из её облака.
    fn new(scene: BuiltScene) -> Self {
        let BuiltScene { cloud, stats, landscape, roads } = scene;
        let points = decimate(&cloud, PREVIEW_MAX_POINTS);
        let mut classes: Vec<u8> = points.chunks_exact(4).map(|p| p[3] as u8).collect();
        classes.sort_unstable();
        classes.dedup();

        let points_shown = (points.len() / 4) as u64;

        Self {
            index: stats.index,
            seed: stats.seed,
            seed_text: stats.seed.to_string(),
            landscape,
            roads,
            frame: super::stats::FRAME_Z_UP.to_string(),
            bbox: stats.bbox,
            points_shown,
            points,
            classes,
            points_total: cloud.points.len() as u64,
            stats,
        }
    }
}

/// Прореженные точки облака в виде `[x, y, z, класс, ...]`.
///
/// Шаг по облаку равномерный и не зависит от порядка классов, поэтому превью
/// воспроизводимо и содержит ровно `limit` точек.
pub fn decimate(cloud: &PointCloud, limit: usize) -> Vec<f32> {
    let total = cloud.points.len();
    if limit == 0 || total == 0 {
        return Vec::new();
    }
    if total <= limit {
        return flatten(cloud, |_| true);
    }

    let step = total as f64 / limit as f64;
    let mut out = Vec::with_capacity(limit * 4);
    for index in 0..limit {
        let source = ((index as f64) * step) as usize;
        let point = &cloud.points[source.min(total - 1)];
        out.push(point.position.x);
        out.push(point.position.y);
        out.push(point.position.z);
        out.push(point.class.code() as f32);
    }
    out
}

fn flatten(cloud: &PointCloud, keep: impl Fn(usize) -> bool) -> Vec<f32> {
    let mut out = Vec::with_capacity(cloud.points.len() * 4);
    for (index, point) in cloud.points.iter().enumerate() {
        if keep(index) {
            out.push(point.position.x);
            out.push(point.position.y);
            out.push(point.position.z);
            out.push(point.class.code() as f32);
        }
    }
    out
}

/// Проверить рецепт и собрать превью сцены `index`.
///
/// Отдельная точка входа для кнопки «Показать сцену»: она не пишет файлов и
/// не занимает задачу генерации, поэтому её можно нажимать во время запуска.
pub fn preview_scene(
    catalog: &super::catalog::Catalog,
    recipe: &Recipe,
    index: u32,
) -> Result<ScenePreview, crate::error::RunnerError> {
    let issues = super::recipe::validate(recipe, catalog);
    if !issues.is_empty() {
        return Err(crate::error::RunnerError::Validation(issues));
    }
    build_scene(catalog, recipe, index).map(ScenePreview::new)
}

#[cfg(test)]
mod tests {
    use generation_core::PointClass;
    use generation_core::point_clouds::PointCloud;

    use super::*;

    fn flat_cloud(count: usize) -> PointCloud {
        let mut cloud = PointCloud::new(PointClass::Ground);
        for index in 0..count {
            let t = index as f32;
            cloud.push(bevy::math::Vec3::new(t * 0.01, t * 0.01, 0.0));
        }
        cloud
    }

    #[test]
    fn small_clouds_are_kept_whole() {
        let cloud = flat_cloud(100);
        let points = decimate(&cloud, PREVIEW_MAX_POINTS);
        assert_eq!(points.len(), 400);
        assert_eq!(points[3], PointClass::Ground.code() as f32);
    }

    #[test]
    fn big_clouds_fill_the_limit_exactly() {
        let cloud = flat_cloud(200_000);
        let points = decimate(&cloud, 5_000);
        assert_eq!(points.len(), 5_000 * 4);
    }

    #[test]
    fn thinning_keeps_every_class_represented() {
        let mut cloud = PointCloud::new(PointClass::Ground);
        for index in 0..10_000 {
            let class = if index % 10 == 0 {
                PointClass::Building
            } else {
                PointClass::Ground
            };
            cloud.points.push(generation_core::point_clouds::Point::new(
                bevy::math::Vec3::new(index as f32, 0.0, 0.0),
                class,
            ));
        }
        let points = decimate(&cloud, 1_000);
        let buildings = points
            .chunks_exact(4)
            .filter(|p| p[3] == PointClass::Building.code() as f32)
            .count();
        assert!(buildings > 50, "зданий в превью: {buildings}");
    }

    #[test]
    fn thinning_is_deterministic() {
        let cloud = flat_cloud(50_000);
        assert_eq!(decimate(&cloud, 3_000), decimate(&cloud, 3_000));
    }

    #[test]
    fn preview_reports_both_totals_and_the_frame() {
        let catalog = super::super::catalog::load_catalog(
            &super::super::test_support::repo_presets(),
        );
        let recipe = Recipe {
            scenes: 1,
            seed: 3,
            terrain: None,
            landscape: "plain".into(),
            max_slope_deg: 25.0,
            elements: vec![super::super::recipe::ElementSpec {
                kind: super::super::recipe::ElementKind::Building,
                preset_id: "rectangular".into(),
                count: 2,
            }],
        };
        let preview = preview_scene(&catalog, &recipe, 0).expect("превью собирается");
        assert_eq!(preview.frame, super::super::stats::FRAME_Z_UP);
        assert_eq!(preview.index, 0);
        assert_eq!(preview.seed, preview.stats.seed);
        assert!(preview.points_shown <= PREVIEW_MAX_POINTS as u64);
        assert_eq!(preview.points.len() as u64, preview.points_shown * 4);
        assert!(preview.points_total >= preview.points_shown);
    }

    #[test]
    fn invalid_recipes_are_rejected_before_composition() {
        let catalog = super::super::catalog::load_catalog(
            &super::super::test_support::repo_presets(),
        );
        let recipe = Recipe {
            scenes: 1,
            seed: 3,
            terrain: None,
            landscape: "no-such-landscape".into(),
            max_slope_deg: 25.0,
            elements: Vec::new(),
        };
        assert!(preview_scene(&catalog, &recipe, 0).is_err());
    }

    fn territory(id: &str) -> Recipe {
        Recipe {
            scenes: 2,
            seed: 17,
            terrain: Some(id.into()),
            landscape: String::new(),
            max_slope_deg: 0.0,
            elements: vec![],
        }
    }

    #[test]
    fn terrain_preview_matches_generator_and_rejects_unknown_ids() {
        let catalog = super::super::catalog::load_catalog(&super::super::test_support::repo_presets());
        let recipe = territory("coastal-village");
        let preview = preview_scene(&catalog, &recipe, 0).unwrap();
        assert_eq!(preview.seed, 17);
        assert_eq!(preview.roads.len(), 2);
        let meta = catalog.meta("terrains", "coastal-village").unwrap();
        let data = generation_core::presets::load_preset_config(&meta).unwrap();
        let reference = terrains_generator::try_generate_from_data(
            &data, generation_core::Seed::new(17), Some(&catalog.presets_root)
        ).unwrap();
        assert_eq!(preview.points, decimate(&reference.point_cloud(), PREVIEW_MAX_POINTS));
        assert_eq!(preview.stats.objects["building"].placed as usize, reference.buildings.len());
        assert_ne!(preview.seed, preview_scene(&catalog, &recipe, 1).unwrap().seed);
        assert!(preview_scene(&catalog, &territory("unknown-terrain"), 0).is_err());
    }

    #[test]
    fn preview_every_terrain_from_disk() {
        let catalog = super::super::catalog::load_catalog(&super::super::test_support::repo_presets());
        for preset in terrains_generator::TerrainPreset::ALL {
            assert!(catalog.terrains.iter().any(|t| t.id == preset.name()), "{}", preset.name());
        }
        for item in &catalog.terrains {
            let view = preview_scene(&catalog, &territory(&item.id), 0)
                .unwrap_or_else(|e| panic!("{} — {e}", item.id));
            assert!(view.points_shown > 0, "{}", item.id);
            assert_eq!(view.points_total, view.stats.points);
            assert_eq!(view.points.len() as u64, view.points_shown * 4);
        }
    }
}
