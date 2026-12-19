//! Profiling harness for every library crate in the workspace.
//!
//! It measures wall time, allocator peak/live bytes and allocation count for
//! generation, point-cloud assembly, LiDAR scanning and XYZ export. It also
//! estimates GPU memory for `terrains-generator` scenes (the viewer spawns both
//! visual meshes and point clouds for every object).
//!
//! Run from the repository root:
//!   cargo run --release -p profiling -- all
//! Sections: landscapes, buildings, plants, terrains, grass, scan, export.

use std::alloc::{GlobalAlloc, Layout, System};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use bevy::math::Vec3;
use buildings_generator::generation::{
    Building, BuildingConfig, BuildingPreset, Part as BuildingPart,
};
use generation_core::Seed;
use generation_core::presets::{PresetStore, load_preset_config};
use landscapes_generator::LandscapePreset;
use landscapes_generator::generation::landscape;
use lidar_simulator::sources::from_terrain_scene;
use lidar_simulator::trajectory::{SceneBounds, TrajectoryKind};
use lidar_simulator::{ScanAccumulator, ScannerConfig};
use plants_generator::generation::grass::generate_tuft;
use plants_generator::generation::instances::{GrassField, GrassInstance};
use plants_generator::{Part as PlantPart, Plant, PlantPreset, PlantType};
use terrains_generator::{TerrainPresetData, TerrainScene, try_generate_from_data};

// ---------------------------------------------------------------------------
// Allocator instrumentation
// ---------------------------------------------------------------------------

struct CountingAlloc;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static TOTAL: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            note_alloc(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            note_alloc(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let out = unsafe { System.realloc(ptr, layout, new_size) };
        if !out.is_null() {
            if new_size >= layout.size() {
                note_alloc(new_size - layout.size());
            } else {
                CURRENT.fetch_sub(layout.size() - new_size, Ordering::Relaxed);
            }
        }
        out
    }
}

fn note_alloc(size: usize) {
    let current = CURRENT.fetch_add(size, Ordering::Relaxed) + size;
    PEAK.fetch_max(current, Ordering::Relaxed);
    TOTAL.fetch_add(size, Ordering::Relaxed);
    ALLOCS.fetch_add(1, Ordering::Relaxed);
}

#[global_allocator]
static ALLOCATOR: CountingAlloc = CountingAlloc;

// ---------------------------------------------------------------------------
// Measurement
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct Snap {
    ms: f64,
    peak_bytes: u64,
    allocated_bytes: u64,
    allocations: u64,
    retained_bytes: u64,
}

impl Snap {
    fn print(&self, section: &str, name: &str, seed: u64, fields: &str) {
        println!(
            "{section}\t{name}\t{seed}\t{:.3}\t{}\t{}\t{}\t{}\t{fields}",
            self.ms,
            self.peak_bytes / 1024,
            self.allocated_bytes / 1024,
            self.allocations,
            self.retained_bytes / 1024,
        );
    }
}

fn measure<T>(f: impl FnOnce() -> T) -> (T, Snap) {
    let base = CURRENT.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let allocated = TOTAL.load(Ordering::Relaxed);
    let allocations = ALLOCS.load(Ordering::Relaxed);
    let started = Instant::now();
    let value = f();
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    let snap = Snap {
        ms,
        peak_bytes: PEAK.load(Ordering::Relaxed).saturating_sub(base) as u64,
        allocated_bytes: TOTAL.load(Ordering::Relaxed).saturating_sub(allocated) as u64,
        allocations: ALLOCS.load(Ordering::Relaxed).saturating_sub(allocations) as u64,
        retained_bytes: CURRENT.load(Ordering::Relaxed).saturating_sub(base) as u64,
    };
    (value, snap)
}

fn header() {
    println!("section\tname\tseed\tms\tpeak_kb\talloc_kb\tallocs\tretained_kb\tfields");
}

fn presets_root() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.join("presets").is_dir() {
        return cwd.join("presets");
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("presets")
}

fn seeds() -> Vec<u64> {
    std::env::var("PROFILE_SEEDS")
        .ok()
        .and_then(|v| {
            v.split(',')
                .map(|s| s.trim().parse::<u64>().ok())
                .collect::<Option<Vec<_>>>()
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec![42, 12648430])
}

// ---------------------------------------------------------------------------
// GPU memory estimator (mirrors the spawn paths in generation-core/visual)
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Copy)]
struct SceneBytes {
    /// GPU vertex+index bytes of all visual meshes (shared once per variant).
    visual_mesh_bytes: u64,
    /// GPU bytes of all point-cloud meshes (position f32x3, color f32x4, size f32).
    cloud_bytes: u64,
    /// Number of Mesh assets uploaded.
    mesh_assets: u64,
    /// Number of point-cloud Mesh assets uploaded.
    cloud_assets: u64,
    /// Number of StandardMaterial assets.
    materials: u64,
    /// Triangles in visual meshes (shared variants counted once).
    visual_triangles: u64,
    /// Triangles pushed into the LiDAR occlusion BVH (grass expanded per instance).
    scan_triangles: u64,
    /// Approximation of spawned ECS entities in the viewer.
    entities: u64,
}

impl SceneBytes {
    fn gpu_mb(&self) -> f64 {
        (self.visual_mesh_bytes + self.cloud_bytes) as f64 / (1024.0 * 1024.0)
    }
}

#[derive(Default, Clone, Copy)]
struct PartTotals {
    entities: u64,
    materials: u64,
    mesh_assets: u64,
    cloud_assets: u64,
    mesh_bytes: u64,
    cloud_bytes: u64,
    triangles: u64,
}

macro_rules! walk_part {
    ($name:ident, $part:ty) => {
        fn $name(part: &$part, totals: &mut PartTotals, count_entities: bool) {
            if count_entities {
                totals.entities += 1;
            }
            let mut verts = 0u64;
            let mut indices = 0u64;
            for face in &part.faces {
                let n = face.points().len();
                if n >= 3 {
                    verts += n as u64;
                    indices += (3 * (n - 2)) as u64;
                }
            }
            if indices > 0 {
                totals.mesh_assets += 1;
                totals.materials += 1;
                totals.mesh_bytes += verts * 24 + indices * 4;
                totals.triangles += indices / 3;
                if count_entities {
                    totals.entities += 1;
                }
            }
            if !part.cloud.is_empty() {
                totals.cloud_assets += 1;
                totals.cloud_bytes += part.cloud.len() as u64 * 32;
                if count_entities {
                    totals.entities += 1;
                }
            }
            for child in &part.children {
                $name(child, totals, count_entities);
            }
        }
    };
}

walk_part!(walk_building_part, BuildingPart);
walk_part!(walk_plant_part, PlantPart);

fn merge(target: &mut SceneBytes, totals: &PartTotals) {
    target.visual_mesh_bytes += totals.mesh_bytes;
    target.cloud_bytes += totals.cloud_bytes;
    target.mesh_assets += totals.mesh_assets;
    target.cloud_assets += totals.cloud_assets;
    target.materials += totals.materials;
    target.visual_triangles += totals.triangles;
    target.scan_triangles += totals.triangles;
    target.entities += totals.entities;
}

fn estimate_scene(scene: &TerrainScene) -> SceneBytes {
    let mut out = SceneBytes::default();
    let hf = &scene.landscape.heightfield;
    let n = hf.n as u64;

    // landscape terrain mesh (shared vertices, smooth normals)
    out.mesh_assets += 1;
    out.materials += 1;
    out.visual_mesh_bytes += n * n * 24 + (n - 1).saturating_mul(n - 1) * 6 * 4;
    out.visual_triangles += (n - 1).saturating_mul(n - 1) * 2;

    // water mesh: only fully wet cells become 6 vertices / 6 indices
    let mut wet_cells = 0u64;
    for j in 0..hf.n.saturating_sub(1) {
        for i in 0..hf.n.saturating_sub(1) {
            let wet = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                .iter()
                .all(|&(i, j)| scene.landscape.water.levels[hf.index(i, j)].is_some());
            if wet {
                wet_cells += 1;
            }
        }
    }
    if wet_cells > 0 {
        out.mesh_assets += 1;
        out.materials += 1;
        out.visual_mesh_bytes += wet_cells * 6 * 24 + wet_cells * 6 * 4;
        out.visual_triangles += wet_cells * 2;
    }
    out.scan_triangles += wet_cells * 2;

    // landscape point clouds (ground + water)
    for cloud in [&scene.landscape.ground_cloud, &scene.landscape.water_cloud] {
        if !cloud.is_empty() {
            out.cloud_assets += 1;
            out.cloud_bytes += cloud.len() as u64 * 32;
        }
    }

    // buildings
    for placed in &scene.buildings {
        out.entities += 1;
        let mut totals = PartTotals::default();
        walk_building_part(&placed.building.root, &mut totals, true);
        merge(&mut out, &totals);
    }

    // trees and bushes
    for placed in scene.trees.iter().chain(&scene.bushes) {
        out.entities += 1;
        let mut totals = PartTotals::default();
        walk_plant_part(&placed.plant.root, &mut totals, true);
        merge(&mut out, &totals);
    }

    // grass: one mesh+material per variant, one combined point cloud, one entity per instance
    let mut variant_instances = vec![0u64; scene.grass.variants.len()];
    for instance in &scene.grass.instances {
        if let Some(count) = variant_instances.get_mut(instance.variant) {
            *count += 1;
        }
    }
    for (variant, tuft) in scene.grass.variants.iter().enumerate() {
        let mut totals = PartTotals::default();
        walk_plant_part(&tuft.part, &mut totals, false);
        out.mesh_assets += totals.mesh_assets;
        out.materials += totals.materials;
        out.visual_mesh_bytes += totals.mesh_bytes;
        out.visual_triangles += totals.triangles;
        // The same variant geometry is pushed once per instance into the scan BVH.
        out.scan_triangles +=
            totals.triangles * variant_instances.get(variant).copied().unwrap_or(0);
    }
    let mut grass_points = 0u64;
    for instance in &scene.grass.instances {
        grass_points += scene.grass.variants[instance.variant].point_cloud.len() as u64;
    }
    if grass_points > 0 {
        out.cloud_assets += 1;
        out.cloud_bytes += grass_points * 32;
    }
    out.entities += 1 + scene.grass.instances.len() as u64 + u64::from(grass_points > 0);

    // scene root
    out.entities += 1;
    out
}

// ---------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------

fn landscapes_section() {
    let seeds = seeds();
    let mut warm = true;
    for preset in LandscapePreset::ALL {
        for &seed in &seeds {
            let config = landscapes_generator::resolve(preset, Seed::new(seed));
            if warm {
                let _ = landscape::generate(&config);
                warm = false;
            }
            let (result, snap) = measure(|| landscape::generate(&config));
            let fields = format!(
                "n={} step={:.2} ground_pts={} water_pts={} water={} min_h={:.1} max_h={:.1}",
                result.heightfield.n,
                result.heightfield.step,
                result.ground_cloud.len(),
                result.water_cloud.len(),
                result.has_water,
                result.min_height,
                result.max_height,
            );
            snap.print("landscape", preset.label(), seed, &fields);
        }
    }
}

fn buildings_section() {
    let seeds = seeds();
    for preset in BuildingPreset::ALL {
        for &seed in &seeds {
            let mut config = BuildingConfig {
                preset,
                ..Default::default()
            };
            config.seed = Seed::new(seed);
            let (building, snap) = measure(|| Building::generate(&config));
            let mut totals = PartTotals::default();
            walk_building_part(&building.root, &mut totals, true);
            let bytes = SceneBytes {
                visual_mesh_bytes: totals.mesh_bytes,
                cloud_bytes: totals.cloud_bytes,
                mesh_assets: totals.mesh_assets,
                cloud_assets: totals.cloud_assets,
                materials: totals.materials,
                visual_triangles: totals.triangles,
                scan_triangles: totals.triangles,
                entities: totals.entities,
            };
            let fields = format!(
                "parts={} tris={} mesh_assets={} cloud_assets={} pts={} vram_mb={:.2}",
                totals.entities,
                totals.triangles,
                totals.mesh_assets,
                totals.cloud_assets,
                building.point_cloud.len(),
                bytes.gpu_mb(),
            );
            snap.print("building", preset.label(), seed, &fields);
        }
    }
}

fn plants_section() {
    let seeds = seeds();
    for preset in PlantPreset::ALL {
        for &seed in &seeds {
            let config = plants_generator::resolve(preset, Seed::new(seed));
            let result = catch_unwind(AssertUnwindSafe(|| {
                if config.plant_type == PlantType::Grass {
                    let (tuft, snap) = measure(|| generate_tuft(&config, Seed::new(seed)));
                    let mut totals = PartTotals::default();
                    walk_plant_part(&tuft.part, &mut totals, true);
                    let bytes = SceneBytes {
                        visual_mesh_bytes: totals.mesh_bytes,
                        cloud_bytes: totals.cloud_bytes,
                        visual_triangles: totals.triangles,
                        ..Default::default()
                    };
                    let fields = format!(
                        "type=grass tris={} pts={} vram_mb={:.2} mesh_assets={} cloud_assets={} entities={}",
                        totals.triangles,
                        tuft.point_cloud.len(),
                        bytes.gpu_mb(),
                        totals.mesh_assets,
                        totals.cloud_assets,
                        totals.entities,
                    );
                    snap.print("plant", preset.label(), seed, &fields);
                } else {
                    let (plant, snap) = measure(|| Plant::generate(&config));
                    let mut totals = PartTotals::default();
                    walk_plant_part(&plant.root, &mut totals, true);
                    let bytes = SceneBytes {
                        visual_mesh_bytes: totals.mesh_bytes,
                        cloud_bytes: totals.cloud_bytes,
                        visual_triangles: totals.triangles,
                        ..Default::default()
                    };
                    let fields = format!(
                        "type=tree tris={} pts={} leaves={} branches={} extent={:.1} vram_mb={:.2} mesh_assets={} cloud_assets={} entities={}",
                        totals.triangles,
                        plant.point_cloud.len(),
                        plant.leaf_count,
                        plant.branch_count,
                        plant.extent,
                        bytes.gpu_mb(),
                        totals.mesh_assets,
                        totals.cloud_assets,
                        totals.entities,
                    );
                    snap.print("plant", preset.label(), seed, &fields);
                }
            }));
            if result.is_err() {
                println!(
                    "plant\t{}\t{seed}\tPANIC\t0\t0\t0\t0\tgeneration panicked",
                    preset.label()
                );
            }
        }
    }
}

fn terrain_metas() -> Vec<generation_core::presets::PresetMeta> {
    let root = presets_root();
    let store = PresetStore::discover("terrains", &root);
    let mut metas = store.presets;
    metas.sort_by(|a, b| a.id.cmp(&b.id));
    metas
}

fn terrains_section() {
    let root = presets_root();
    let seeds = seeds();
    let filter: Option<Vec<String>> = std::env::var("PROFILE_TERRAIN_IDS").ok().map(|value| {
        value
            .split(',')
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty())
            .collect()
    });
    for meta in terrain_metas() {
        if let Some(ids) = &filter {
            if !ids.iter().any(|id| id == &meta.id) {
                continue;
            }
        }
        let Some(data) = load_preset_config::<TerrainPresetData>(&meta) else {
            println!(
                "terrain\t{}\t0\tCONFIG_ERROR\t0\t0\t0\t0\tconfig not readable",
                meta.id
            );
            continue;
        };
        for &seed in &seeds {
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                let (scene, snap) =
                    measure(|| try_generate_from_data(&data, Seed::new(seed), Some(&root)));
                let scene = match scene {
                    Ok(scene) => scene,
                    Err(error) => {
                        println!("terrain\t{}\t{seed}\tERROR\t0\t0\t0\t0\t{}", meta.id, error);
                        return;
                    }
                };
                let estimate = estimate_scene(&scene);
                let (cloud, cloud_snap) = measure(|| scene.point_cloud());
                let fields = format!(
                    "trees={} bushes={} grass={} variants={} buildings={} gen_ms={:.1} grass_ms={:.1} \
                     cloud_pts={} cloud_mb={:.2} gpu_mb={:.2} mesh_assets={} cloud_assets={} mats={} \
                     visual_tris={} scan_tris={} entities={}",
                    scene.trees.len(),
                    scene.bushes.len(),
                    scene.grass.len(),
                    scene.grass.variants.len(),
                    scene.buildings.len(),
                    scene.generation_time.as_secs_f64() * 1000.0,
                    scene.grass_generation_time.as_secs_f64() * 1000.0,
                    cloud.len(),
                    cloud.len() as f64 * 32.0 / (1024.0 * 1024.0),
                    estimate.gpu_mb(),
                    estimate.mesh_assets,
                    estimate.cloud_assets,
                    estimate.materials,
                    estimate.visual_triangles,
                    estimate.scan_triangles,
                    estimate.entities,
                );
                snap.print("terrain", &meta.id, seed, &fields);
                cloud_snap.print("terrain_cloud", &meta.id, seed, "point_cloud()");
            }));
            if outcome.is_err() {
                println!(
                    "terrain\t{}\t{seed}\tPANIC\t0\t0\t0\t0\tgeneration panicked",
                    meta.id
                );
            }
        }
    }
}

fn grass_section() {
    let count: usize = std::env::var("PROFILE_GRASS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000);
    let config = plants_generator::resolve(PlantPreset::SparseGrass, Seed::new(42));

    let (_, per_instance) = measure(|| {
        let mut faces = 0usize;
        for index in 0..count {
            faces += generate_tuft(&config, Seed::new(index as u64))
                .part
                .faces
                .len();
        }
        std::hint::black_box(faces);
    });
    per_instance.print("grass", "individual_generate_tuft", count as u64, "");

    let (field, pool) = measure(|| {
        let mut field = GrassField::variants(&[config.clone()], 4, Seed::new(42));
        field.instances = (0..count)
            .map(|index| GrassInstance {
                variant: index % 4,
                position: Vec3::new((index % 100) as f32, (index / 100) as f32, 0.0),
                rotation: index as f32 * 0.7,
                scale: 0.8 + (index % 5) as f32 * 0.1,
            })
            .collect();
        field
    });
    pool.print("grass", "variant_pool_and_instances", count as u64, "");

    let (cloud, cloud_snap) = measure(|| field.point_cloud());
    let variants_tris: u64 = field
        .variants
        .iter()
        .map(|tuft| {
            tuft.part
                .faces
                .iter()
                .map(|face| face.points().len().saturating_sub(2) as u64)
                .sum::<u64>()
        })
        .sum();
    let fields = format!(
        "points={} cloud_mb={:.2} variants={} variant_tris={}",
        cloud.len(),
        cloud.len() as f64 * 32.0 / (1024.0 * 1024.0),
        field.variants.len(),
        variants_tris,
    );
    cloud_snap.print("grass", "combined_point_cloud", count as u64, &fields);
}

fn selected_terrain_ids() -> Vec<String> {
    if let Ok(value) = std::env::var("PROFILE_SCAN_IDS") {
        let ids: Vec<String> = value
            .split(',')
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty())
            .collect();
        if !ids.is_empty() {
            return ids;
        }
    }
    let all: Vec<String> = terrain_metas().into_iter().map(|meta| meta.id).collect();
    let wanted = [
        "open-field",
        "forest",
        "conifer-forest",
        "residential-city",
        "skyscraper-city",
        "river",
        "beach",
        "village",
    ];
    let mut picked: Vec<String> = wanted
        .iter()
        .filter(|id| all.iter().any(|existing| existing == *id))
        .map(|id| id.to_string())
        .collect();
    if picked.is_empty() {
        picked = all;
    }
    picked
}

fn scan_section() {
    let root = presets_root();
    let frames: usize = std::env::var("PROFILE_SCAN_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    let store = PresetStore::discover("terrains", &root);
    let metas: Vec<_> = selected_terrain_ids()
        .into_iter()
        .filter_map(|id| store.meta(&id).cloned())
        .collect();

    for meta in metas {
        let Some(data) = load_preset_config::<TerrainPresetData>(&meta) else {
            continue;
        };
        for &seed in &[42u64] {
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                let scene = match try_generate_from_data(&data, Seed::new(seed), Some(&root)) {
                    Ok(scene) => scene,
                    Err(error) => {
                        println!("scan\t{}\t{seed}\tERROR\t0\t0\t0\t0\t{}", meta.id, error);
                        return;
                    }
                };
                let estimate = estimate_scene(&scene);
                let (scan_scene, build_snap) = measure(|| from_terrain_scene(&scene));
                drop(scene);

                let Some(bounds) = SceneBounds::from_cloud(&scan_scene.cloud) else {
                    println!(
                        "scan\t{}\t{seed}\tEMPTY\t0\t0\t0\t0\tscene has no points",
                        meta.id
                    );
                    return;
                };
                let base = ScannerConfig {
                    sample_step: 0.25,
                    noise_probability: 0.02,
                    ..Default::default()
                };

                let pose = bounds.trajectory(TrajectoryKind::Orbit, 1, Seed::new(7))[0];
                let config = bounds.fit_config(pose, &base);
                let (frame, single_snap) =
                    measure(|| scan_scene.scan(pose, &config, Seed::new(11)).unwrap());
                let single_points = frame.cloud.len();
                drop(frame);

                let poses = bounds.trajectory(TrajectoryKind::Orbit, frames, Seed::new(7));
                let (accumulated, multi_snap) = measure(|| {
                    let mut accumulator = ScanAccumulator::new(scan_scene.cloud.len());
                    for (index, pose) in poses.iter().enumerate() {
                        let config = bounds.fit_config(*pose, &base);
                        let frame = scan_scene
                            .scan(*pose, &config, Seed::new(index as u64))
                            .unwrap();
                        accumulator.add(&frame);
                    }
                    accumulator
                });

                let fields = format!(
                    "src_pts={} scan_tris={} gpu_mb={:.2} build_ms={:.1} single_pts={} frames={} scan_pts={} seen={}",
                    scan_scene.cloud.len(),
                    estimate.scan_triangles,
                    estimate.gpu_mb(),
                    build_snap.ms,
                    single_points,
                    frames,
                    accumulated.cloud.len(),
                    accumulated.frames,
                );
                build_snap.print("scan_build", &meta.id, seed, &fields);
                single_snap.print(
                    "scan_1frame",
                    &meta.id,
                    seed,
                    &format!("points={single_points}"),
                );
                multi_snap.print("scan_multi", &meta.id, seed, &format!("frames={frames}"));
            }));
            if outcome.is_err() {
                println!(
                    "scan\t{}\t{seed}\tPANIC\t0\t0\t0\t0\tscan panicked",
                    meta.id
                );
            }
        }
    }
}

fn export_section() {
    let root = presets_root();
    let store = PresetStore::discover("terrains", &root);
    let id = "conifer-forest";
    let Some(meta) = store.meta(id).cloned() else {
        return;
    };
    let Some(data) = load_preset_config::<TerrainPresetData>(&meta) else {
        return;
    };
    let scene = try_generate_from_data(&data, Seed::new(42), Some(&root)).unwrap();
    let cloud = scene.point_cloud();

    let (text, to_xyz) = measure(|| generation_core::point_clouds::export::to_xyz(&cloud));
    let out = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("profiling")
        .join("export.xyz");
    let (_, write) = measure(|| {
        generation_core::point_clouds::export::write_xyz(&cloud, &out).expect("write xyz")
    });
    to_xyz.print(
        "export",
        "to_xyz",
        42,
        &format!(
            "points={} bytes={} str_mb={:.2}",
            cloud.len(),
            text.len(),
            text.len() as f64 / 1048576.0
        ),
    );
    write.print(
        "export",
        "write_xyz",
        42,
        &format!("file={}", out.display()),
    );
}

// ---------------------------------------------------------------------------

fn main() {
    let section = std::env::args().nth(1).unwrap_or_else(|| "all".to_string());
    header();
    match section.as_str() {
        "landscapes" => landscapes_section(),
        "buildings" => buildings_section(),
        "plants" => plants_section(),
        "terrains" => terrains_section(),
        "grass" => grass_section(),
        "scan" => scan_section(),
        "export" => export_section(),
        "all" => {
            landscapes_section();
            buildings_section();
            plants_section();
            terrains_section();
            grass_section();
            scan_section();
            export_section();
        }
        other => eprintln!("unknown section: {other}"),
    }
}
