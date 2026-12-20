//! Один и тот же путь сборки для предпросмотра и экспорта.
use std::collections::BTreeMap;

use bevy::math::Vec3;
use generation_core::Occupancy;
use generation_core::{PointCloud, Seed, presets::load_preset_config};
use lidar_simulator::{ScanAccumulator, ScanScene, ScannerConfig};
use rand::seq::index;
use terrains_generator::{TerrainPresetData, sources::choose, try_generate_from_data};

use super::{
    catalog::Catalog,
    recipe::{Recipe, TerrainScan},
    stats::{ObjectCounts, ScanInfo, SceneStats, cloud_stats},
};
use crate::error::RunnerError;

pub(super) struct Terrain {
    group: u32,
    id: String,
    scene: ScanScene,
    sites: Vec<Vec3>,
    objects: BTreeMap<String, ObjectCounts>,
}

fn select(scan: &TerrainScan, seed: Seed) -> &str {
    let choices: Vec<_> = scan.weights.iter().collect();
    choices[choose(&choices, |(_, w)| **w, &mut seed.with_label("preset").rng())].0
}

impl Terrain {
    fn build(
        catalog: &Catalog,
        scan: &TerrainScan,
        seed: Seed,
        group: u32,
    ) -> Result<Self, RunnerError> {
        let id = select(scan, seed);
        let data: TerrainPresetData = catalog
            .meta("terrains", id)
            .and_then(|meta| load_preset_config(&meta))
            .ok_or_else(|| RunnerError::UnsupportedPreset { id: id.into() })?;
        let terrain = try_generate_from_data(&data, seed, Some(&catalog.presets_root))
            .map_err(RunnerError::Scan)?;
        let objects = [
            ("building", terrain.buildings.len()),
            ("tree", terrain.trees.len()),
            ("bush", terrain.bushes.len()),
            ("grass", terrain.grass.len()),
        ]
        .into_iter()
        .map(|(kind, n)| {
            (
                kind.into(),
                ObjectCounts {
                    requested: 0,
                    placed: n as u32,
                },
            )
        })
        .collect();
        // Станции располагаются на сухих узлах сетки вне контуров зданий.
        let hf = &terrain.landscape.heightfield;
        let sites = hf
            .nodes()
            .filter_map(|(i, j, xy)| {
                if terrain.landscape.water.levels[hf.index(i, j)].is_some()
                    || xy.abs().max_element() > 40.0
                    || terrain
                        .buildings
                        .iter()
                        .any(|b| b.footprint.intersects(&Occupancy::circle(xy, 0.2)))
                {
                    return None;
                }
                Some(xy.extend(hf.get(i, j) + scan.height))
            })
            .collect::<Vec<_>>();
        if sites.len() < scan.stations as usize {
            return Err(RunnerError::Scan(
                "недостаточно свободных позиций для станций".into(),
            ));
        }
        Ok(Self {
            group,
            id: id.into(),
            scene: lidar_simulator::sources::from_terrain(&terrain),
            sites,
            objects,
        })
    }
}

pub(super) fn generate(
    catalog: &Catalog,
    recipe: &Recipe,
    index: u32,
    cache: &mut Option<Terrain>,
) -> Result<(PointCloud, SceneStats), RunnerError> {
    let Some(scan) = &recipe.scan else {
        let scene = super::scene::compose(catalog, recipe, index)?;
        let cloud = super::merge::scene_cloud(&scene);
        let stats = super::stats::scene_stats(index, &scene, &cloud, String::new(), 0, 0);
        return Ok((cloud, stats));
    };
    if scan.shots_per_terrain == 0 || scan.weights.is_empty() {
        return Err(RunnerError::Scan("не задан план съёмки".into()));
    }
    let group = index / scan.shots_per_terrain;
    let base = Seed::new(recipe.seed);
    let terrain_seed = base.with_label("terrain").child(group.into());
    if cache.as_ref().is_none_or(|t| t.group != group) {
        *cache = None;
        *cache = Some(Terrain::build(catalog, scan, terrain_seed, group)?);
    }
    let terrain = cache.as_ref().unwrap();
    let seed = base.child(index.into());
    let mut rng = seed.with_label("stations").rng();
    let config = ScannerConfig {
        sample_step: scan.sample_step,
        noise_probability: scan.noise_probability / scan.stations.max(1) as f32,
        ..Default::default()
    };
    let mut combined = ScanAccumulator::new(terrain.scene.cloud.len());
    let mut stations = Vec::new();
    let selected = index::sample(&mut rng, terrain.sites.len(), scan.stations as usize);
    for (station, site) in selected.iter().enumerate() {
        let Vec3 { x, y, z } = terrain.sites[site];
        stations.push([x, y, z]);
        let frame = terrain
            .scene
            .scan_spherical(Vec3::new(x, z, -y), &config, seed.child(station as u64))
            .map_err(|e| RunnerError::Scan(e.into()))?;
        combined.add(&frame);
    }
    let mut cloud = combined.cloud;
    if cloud.is_empty() {
        return Err(RunnerError::Scan("нет видимых точек".into()));
    }
    // Сканер работает в Y-up, XYZ и предпросмотр раннера — в Z-up.
    for point in &mut cloud.points {
        let p = point.position;
        point.position = Vec3::new(p.x, -p.z, p.y);
    }
    let mut stats = cloud_stats(index, seed.value(), &cloud, terrain.objects.clone());
    stats.scan = Some(ScanInfo {
        group,
        terrain: terrain.id.clone(),
        stations,
    });
    Ok((cloud, stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::{
        catalog::load_catalog,
        job::{BatchOptions, run_batch},
        preview::preview_scene,
        recipe::validate,
        test_support::repo_presets,
    };

    fn plan() -> TerrainScan {
        TerrainScan {
            weights: BTreeMap::from([("open-field".into(), 1.0)]),
            shots_per_terrain: 2,
            stations: 2,
            height: 24.0,
            sample_step: 1.0,
            noise_probability: 0.0,
        }
    }

    #[test]
    fn choice_is_weighted_and_repeatable() {
        let mut scan = plan();
        scan.weights.insert("forest".into(), 9.0);
        let mut forest = 0;
        for i in 0..1000 {
            let id = select(&scan, Seed::new(i));
            assert_eq!(id, select(&scan, Seed::new(i)));
            forest += usize::from(id == "forest");
        }
        assert!((850..950).contains(&forest));
    }

    #[test]
    fn preview_matches_export_and_splits_keep_terrain_groups_together() {
        let catalog = load_catalog(&repo_presets());
        let mut recipe = Recipe {
            scenes: 3,
            seed: 3,
            landscape: String::new(),
            elements: vec![],
            max_slope_deg: 0.0,
            scan: Some(plan()),
        };
        assert!(validate(&recipe, &catalog).is_empty());
        let preview = preview_scene(&catalog, &recipe, 1).unwrap();
        let dir = std::env::temp_dir().join(format!("terrain-scan-{}", std::process::id()));
        let report = run_batch(
            &catalog,
            &recipe,
            &BatchOptions {
                output_dir: dir.clone(),
                job_id: "scan".into(),
                cancel: Default::default(),
            },
            &mut |_| {},
        );
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(report.totals.presets["terrains/open-field"], 3);
        assert_eq!(report.scenes[1].points, preview.points_total);
        assert_eq!(report.scenes[1].bbox, preview.bbox);
        assert!(preview.points_total > 0);
        assert_eq!(report.scenes[1].scan.as_ref().unwrap().stations.len(), 2);
        let train = |i: usize| report.split.train.contains(&report.scenes[i].file);
        assert_eq!(train(0), train(1));
        assert_ne!(train(1), train(2));
        for scene in report.scenes {
            assert!(dir.join(scene.file).is_file());
        }
        std::fs::remove_dir_all(dir).unwrap();
        recipe
            .scan
            .as_mut()
            .unwrap()
            .weights
            .insert("forest".into(), -1.0);
        assert!(!validate(&recipe, &catalog).is_empty());
    }
}
