//! Terrain-level splits and streaming scan export. No Tauri/runtime required.
use generation_core::{
    PointClass, Seed,
    presets::{PresetStore, load_preset_config},
};
use lidar_simulator::{
    Sampling, ScanAccumulator, ScannerConfig, sources, trajectory::TrajectoryKind,
};
use rand::{RngExt, seq::SliceRandom};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{BufWriter, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use terrains_generator::{TerrainPresetData, try_generate_from_data};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shot {
    Single,
    Sphere,
    Orbit,
    Line,
    Polyline,
    Bezier,
    Stations,
    Ground,
    Studio,
}
impl Shot {
    fn path(self, frames: usize) -> (TrajectoryKind, usize, bool) {
        use TrajectoryKind as T;
        match self {
            Self::Single => (T::Stations, 1, false),
            Self::Sphere => (T::Stations, 1, true),
            Self::Orbit => (T::Orbit, frames, false),
            Self::Line => (T::Line, frames, false),
            Self::Polyline => (T::Polyline, frames, false),
            Self::Bezier => (T::Bezier, frames, false),
            Self::Studio => (T::Stations, frames, false),
            Self::Ground | Self::Stations => (T::Stations, frames, true),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    pub seed: u64,
    pub terrains: u32,
    pub validation: f64,
    pub weights: BTreeMap<String, u32>,
    pub shots: Vec<Shot>,
    pub frames: usize,
    pub rays: bool,
    pub density: Option<f32>,
    pub step: f32,
    pub auto_fov: bool,
    pub hfov: f32,
    pub vfov: f32,
    pub noise: f32,
    pub extent: f32,
    pub transmission: f32,
    pub budget: usize,
    pub voxel: f32,
    pub studio: Option<StudioRoute>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudioRoute {
    pub poses: Vec<([f32; 3], [f32; 4])>,
    pub sphere: bool,
    pub scatter: f32,
    pub reflection: f32,
}
impl StudioRoute {
    fn poses(&self) -> Result<Vec<lidar_simulator::ScannerPose>, Error> {
        use bevy::prelude::{Quat, Vec3};
        if !(1..=10000).contains(&self.poses.len()) {
            return Err("Пустой или слишком длинный маршрут".into());
        }
        self.poses
            .iter()
            .map(|&(p, q)| {
                let position = Vec3::from_array(p);
                let rotation = Quat::from_array(q);
                if !position.is_finite() || !rotation.is_normalized() {
                    return Err("Ошибка координат Studio".into());
                }
                Ok(lidar_simulator::ScannerPose { position, rotation })
            })
            .collect()
    }
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            seed: 42,
            terrains: 5,
            validation: 0.2,
            weights: BTreeMap::new(),
            shots: vec![Shot::Single, Shot::Bezier],
            frames: 5,
            rays: true,
            density: Some(4.),
            step: 0.25,
            auto_fov: true,
            hfov: 90.,
            vfov: 70.,
            noise: 0.004,
            extent: 1.2,
            transmission: 0.28,
            budget: 250000,
            voxel: 0.1,
            studio: None,
        }
    }
}
#[derive(Default, Clone, Serialize, Debug)]
pub struct Progress {
    pub terrains: u32,
    pub scans: u64,
    pub points: u64,
    pub bytes: u64,
    pub elapsed_ms: u64,
    pub cancelled: bool,
    pub presets: BTreeMap<String, u64>,
    pub objects: BTreeMap<String, u64>,
    pub classes: BTreeMap<String, u64>,
    pub splits: BTreeMap<String, u64>,
}
fn split(plan: &Plan) -> Vec<bool> {
    let n = plan.terrains as usize;
    let count = if plan.validation == 0. || n < 2 {
        0
    } else {
        ((n as f64 * plan.validation).round() as usize).clamp(1, n - 1)
    };
    let mut val = vec![false; n];
    val[..count].fill(true);
    val.shuffle(&mut Seed(plan.seed).with_label("split").rng());
    val
}

type Error = Box<dyn std::error::Error + Send + Sync>;

struct PartialScan<'a>(&'a Path);

impl Drop for PartialScan<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0);
    }
}
pub fn generate(
    root: &Path,
    out: &Path,
    plan: &Plan,
    cancel: &AtomicBool,
    mut notify: impl FnMut(&Progress),
) -> Result<Progress, Error> {
    let start = Instant::now();
    if !(1..=1_000_000).contains(&plan.terrains)
        || !(1..=10000).contains(&plan.frames)
        || !(1..=1024).contains(&plan.shots.len())
        || !(0.0..1.).contains(&plan.validation)
        || (plan.terrains == 1 && plan.validation > 0.)
        || !(0.0..=10.).contains(&plan.voxel)
        || plan.density.is_some_and(|d| !(0.01..=10000.).contains(&d))
    {
        return Err("Проверьте параметры. Для разбиения нужны минимум две территории.".into());
    }
    let base = ScannerConfig {
        horizontal_fov: plan.hfov.to_radians(),
        vertical_fov: plan.vfov.to_radians(),
        sample_step: plan.step,
        noise_probability: plan.noise,
        noise_extent: plan.extent,
        ..Default::default()
    };
    base.validate()?;
    let mut sampling = Sampling {
        rays: plan.rays,
        transmission: plan.transmission,
        ray_budget: plan.budget,
        ..Sampling::realistic()
    };
    let custom = if plan.shots.iter().any(|s| matches!(s, Shot::Studio)) {
        let route = plan.studio.as_ref().ok_or("Не задан маршрут Studio")?;
        sampling.scatter = route.scatter;
        sampling.reflection = route.reflection;
        Some((route.poses()?, route.sphere))
    } else {
        None
    };
    sampling.validate()?;
    let store = PresetStore::discover("terrains", root);
    let mut choices = vec![];
    let mut total = 0u64;
    for (id, &weight) in &plan.weights {
        if weight == 0 {
            continue;
        }
        let meta = store
            .meta(id)
            .ok_or_else(|| format!("Неизвестная территория {id}"))?;
        let data: TerrainPresetData =
            load_preset_config(meta).ok_or_else(|| format!("Не читается {id}"))?;
        data.validate()?;
        total += u64::from(weight);
        choices.push((total, id, data));
    }
    if total == 0 {
        return Err("Выберите хотя бы одну территорию с положительным весом".into());
    }
    fs::create_dir_all(
        out.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    fs::create_dir(out).map_err(|e| format!("Нужна новая папка {} — {e}", out.display()))?;
    fs::write(out.join("plan.json"), serde_json::to_vec_pretty(plan)?)?;
    let mut manifest = BufWriter::new(File::create(out.join("manifest.jsonl"))?);
    let mut stats = Progress::default();
    let mut voxels = HashSet::new();
    'terrain: for (i, val) in split(plan).into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            stats.cancelled = true;
            break;
        }
        let group = if val { "validation" } else { "train" };
        let seed = Seed(plan.seed).with_label("terrain").child(i as u64);
        let draw = seed.with_label("preset").rng().random_range(0..total);
        let (_, id, data) = &choices[choices.partition_point(|x| x.0 <= draw)];
        let terrain = try_generate_from_data(data, seed, Some(root))?;
        let counts = [
            ("buildings", terrain.buildings.len()),
            ("trees", terrain.trees.len()),
            ("bushes", terrain.bushes.len()),
            ("grass", terrain.grass.len()),
        ];
        let landscape = terrain.landscape_name.clone();
        let scene = sources::from_terrain_with_cloud(&terrain, !plan.rays);
        drop(terrain);
        let bounds = scene.bounds().ok_or("Нет геометрии")?;
        let dir = out.join(group);
        fs::create_dir_all(&dir)?;
        for (j, &shot) in plan.shots.iter().enumerate() {
            let shot_seed = seed.with_label("scan").child(j as u64);
            let (kind, n, mut sphere) = shot.path(plan.frames);
            let poses = if matches!(shot, Shot::Studio) {
                let (path, full) = custom.as_ref().ok_or("Нет траектории Studio")?;
                sphere = *full;
                path.clone()
            } else if matches!(shot, Shot::Ground) {
                scene.ground_stations(n, 1.7, shot_seed)?
            } else {
                bounds.randomized(kind, n, shot_seed)
            };
            let n = poses.len();
            let fixed = bounds.plan(&poses, &base, plan.auto_fov);
            let name = format!("{group}/{i:06}_{j:03}.xyz");
            let tmp = out.join(&name).with_extension("part");
            let _partial = PartialScan(&tmp);
            let mut w = BufWriter::with_capacity(256 * 1024, File::create(&tmp)?);
            let mut point_count = 0u64;
            let mut classes = [0u64; 256];
            let mut acc = ScanAccumulator::new(scene.cloud.len());
            let mut path = Vec::with_capacity(n);
            voxels.clear();
            for (k, &pose) in poses.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    stats.cancelled = true;
                    break 'terrain;
                }
                let config = bounds.for_frame(pose, &fixed, plan.density, n);
                path.push(serde_json::json!({"position":pose.position.to_array(),"quaternion":pose.rotation.to_array(),"step":config.sample_step}));
                let mut frame = scene.measure(
                    pose,
                    &config,
                    shot_seed.child(k as u64),
                    Sampling { sphere, ..sampling },
                )?;
                if plan.voxel > 0. && plan.rays {
                    frame.cloud.points.retain(|p| {
                        p.class == PointClass::LowNoise
                            || voxels.insert((
                                (p.position / plan.voxel).floor().as_ivec3(),
                                p.class.code(),
                            ))
                    });
                }
                acc.add(&frame);
                point_count += acc.cloud.len() as u64;
                for p in &acc.cloud.points {
                    let v = p.position;
                    let code = p.class.code();
                    classes[code as usize] += 1;
                    writeln!(w, "{} {} {} {}", code, v.x, -v.z, v.y)?;
                }
                acc.cloud.points.clear();
            }
            if point_count == 0 {
                return Err(format!("Пустой снимок {i}/{j} ({id}). Проверьте FOV и шаг.").into());
            }
            w.flush()?;
            let bytes = w.get_ref().metadata()?.len();
            drop(w);
            fs::rename(&tmp, out.join(&name))?;
            let record = serde_json::json!({"file":name,"terrain":i,"seed":seed.0,"preset":id,"landscape":landscape,"objects":counts,"shot":shot,"split":group,"points":point_count,"poses_y_up":path,"fov_deg":if sphere{[360.,180.]}else{[fixed.horizontal_fov.to_degrees(),fixed.vertical_fov.to_degrees()]}});
            serde_json::to_writer(&mut manifest, &record)?;
            writeln!(manifest)?;
            manifest.flush()?;
            if j == 0 {
                stats.terrains += 1;
                *stats.presets.entry((*id).clone()).or_default() += 1;
                *stats.splits.entry(group.into()).or_default() += 1;
                for (key, count) in counts {
                    *stats.objects.entry(key.into()).or_default() += count as u64;
                }
            }
            for (code, count) in classes.into_iter().enumerate().filter(|(_, n)| *n > 0) {
                *stats.classes.entry(code.to_string()).or_default() += count;
            }
            stats.scans += 1;
            stats.points += point_count;
            stats.bytes += bytes;
            stats.elapsed_ms = start.elapsed().as_millis() as u64;
            notify(&stats);
        }
    }
    fs::write(out.join("run.json"), serde_json::to_vec_pretty(&stats)?)?;
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terrain_split_is_seeded_and_nonempty() {
        let plan = Plan {
            terrains: 37,
            validation: 0.2,
            ..Plan::default()
        };
        assert_eq!(split(&plan), split(&plan));
        assert_eq!(split(&plan).iter().filter(|&&v| v).count(), 7);
    }
    #[test]
    fn composites_stream_to_separate_terrain_splits() {
        let plan = Plan {
            terrains: 2,
            shots: vec![Shot::Bezier, Shot::Sphere],
            weights: BTreeMap::from([("open-field".into(), 1)]),
            budget: 2000,
            frames: 3,
            ..Plan::default()
        };
        let out = std::env::temp_dir().join(format!("lidar-composites-{}", std::process::id()));
        let stats = generate(
            &super::super::test_support::repo_presets(),
            &out,
            &plan,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        assert_eq!((stats.terrains, stats.scans), (2, 4));
        assert_eq!(stats.splits["train"], 1);
        assert_eq!(stats.splits["validation"], 1);
        let mut points = 0;
        for line in fs::read_to_string(out.join("manifest.jsonl"))
            .unwrap()
            .lines()
        {
            let record: serde_json::Value = serde_json::from_str(line).unwrap();
            let file = out.join(record["file"].as_str().unwrap());
            let count = fs::read_to_string(file).unwrap().lines().count() as u64;
            assert_eq!(Some(count), record["points"].as_u64());
            points += count;
        }
        assert_eq!(points, stats.points);
        fs::remove_dir_all(out).unwrap();
    }

    #[test]
    fn cancelled_job_has_complete_files_only() {
        let plan = Plan {
            terrains: 2,
            weights: BTreeMap::from([("open-field".into(), 1)]),
            shots: vec![Shot::Ground, Shot::Sphere],
            frames: 1,
            budget: 5000,
            ..Plan::default()
        };
        let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/test-terrain-{}", std::process::id()));
        let flag = AtomicBool::new(false);
        let result = generate(
            &super::super::test_support::repo_presets(),
            &out,
            &plan,
            &flag,
            |_| flag.store(true, Ordering::Relaxed),
        )
        .unwrap();
        assert!(result.cancelled);
        assert_eq!(result.scans, 1);
        assert_eq!(result.classes.values().sum::<u64>(), result.points);
        let record: serde_json::Value =
            serde_json::from_slice(&fs::read(out.join("manifest.jsonl")).unwrap()).unwrap();
        assert_eq!(
            fs::read_to_string(out.join(record["file"].as_str().unwrap()))
                .unwrap()
                .lines()
                .count() as u64,
            result.points
        );
    }
}
