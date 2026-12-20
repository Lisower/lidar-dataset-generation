//! Общая точка сборки полного облака для предпросмотра и экспорта.
use std::collections::BTreeMap;

use generation_core::{PointCloud, Seed, presets::load_preset_config};
use terrains_generator::{TerrainPresetData, try_generate_from_data};

use super::catalog::Catalog;
use super::recipe::Recipe;
use super::stats::{ObjectCounts, SceneStats, cloud_stats, scene_stats};
use crate::error::RunnerError;

pub(super) struct BuiltScene {
    pub cloud: PointCloud,
    pub stats: SceneStats,
    pub landscape: String,
    pub roads: Vec<Vec<[f32; 3]>>,
}

pub(super) fn build_scene(
    catalog: &Catalog,
    recipe: &Recipe,
    index: u32,
) -> Result<BuiltScene, RunnerError> {
    let Some(id) = &recipe.terrain else {
        let scene = super::scene::compose(catalog, recipe, index)?;
        let cloud = super::merge::scene_cloud(&scene);
        return Ok(BuiltScene {
            stats: scene_stats(index, &scene, &cloud, String::new(), 0, 0),
            landscape: scene.landscape_name,
            roads: Vec::new(),
            cloud,
        });
    };

    let meta = catalog
        .meta("terrains", id)
        .ok_or_else(|| RunnerError::MissingPreset {
            category: "terrains".into(),
            id: id.clone(),
        })?;
    let data = load_preset_config::<TerrainPresetData>(&meta)
        .ok_or_else(|| RunnerError::UnsupportedPreset { id: id.clone() })?;
    // Первую сцену можно сопоставить с CLI по введённому seed.
    let seed = Seed::new(recipe.seed);
    let seed = if index == 0 {
        seed
    } else {
        seed.child(u64::from(index))
    };
    let scene =
        try_generate_from_data(&data, seed, Some(&catalog.presets_root)).map_err(|message| {
            RunnerError::Terrain {
                id: id.clone(),
                message,
            }
        })?;
    let cloud = scene.point_cloud();
    let counts = |requested: usize, placed: usize| ObjectCounts {
        requested: requested as u32,
        placed: placed as u32,
    };
    let plan = &scene.stats;
    let objects = BTreeMap::from([
        (
            "building".into(),
            counts(plan.buildings, scene.buildings.len()),
        ),
        ("tree".into(), counts(plan.trees, scene.trees.len())),
        ("bush".into(), counts(plan.bushes, scene.bushes.len())),
        ("grass".into(), counts(plan.grass, scene.grass.len())),
    ]);
    let roads = scene
        .road_paths()
        .into_iter()
        .map(|path| path.points.iter().map(|p| p.to_array()).collect())
        .collect();
    Ok(BuiltScene {
        stats: cloud_stats(index, seed.value(), &cloud, objects),
        landscape: scene.landscape_name,
        roads,
        cloud,
    })
}
