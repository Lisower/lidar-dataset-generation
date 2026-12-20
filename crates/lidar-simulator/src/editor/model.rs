use super::*;
use generation_core::presets::{PresetMeta, PresetStore};
use lidar_simulator::{
    ScanAccumulator, ScanFrame,
    trajectory::{self, SceneBounds, TrajectoryKind},
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    time::{SystemTime, UNIX_EPOCH},
};

pub const KINDS: [&str; 6] = ["Безье", "Ломаная", "Прямая", "Орбита", "Станции", "Штативы"];
pub const LAYERS: [&str; 5] = ["Рельеф", "Здания", "Растительность", "Вода", "Шум"];
pub const COLORS: [u32; 5] = [0x839891, 0xcdd9e8, 0x54bc86, 0x429cd8, 0xff845f];

pub fn class_id(c: PointClass) -> usize {
    match c {
        PointClass::Building => 1,
        PointClass::Vegetation => 2,
        PointClass::Water => 3,
        PointClass::LowNoise => 4,
        _ => 0,
    }
}
pub fn home() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap();
    if dir.join("presets").is_dir() {
        dir.to_owned()
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }
}
type Task<T> = Mutex<mpsc::Receiver<Result<T, String>>>;
fn worker<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Task<T> {
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    Mutex::new(rx)
}
fn poll<T>(task: &mut Option<Task<T>>) -> Option<Result<T, String>> {
    let answer = task.as_mut()?.get_mut().ok()?.try_recv();
    if matches!(answer, Err(mpsc::TryRecvError::Empty)) {
        return None;
    }
    *task = None;
    Some(answer.unwrap_or_else(|_| Err("Ошибка фоновой задачи".into())))
}
pub struct WorldData {
    pub scene: Arc<ScanScene>,
    pub bounds: SceneBounds,
    pub meshes: Vec<(usize, Mesh)>,
}
fn load(meta: PresetMeta, root: PathBuf, seed: u64) -> Result<WorldData, String> {
    let seed = Seed(seed).with_label("terrain").child(0);
    let scene = lidar_simulator::sources::from_preset(&meta, &root, seed, 0.4)?;
    let bounds = scene.bounds().ok_or("Пустая сцена")?;
    let meshes = super::view::geometry(&scene);
    Ok(WorldData {
        scene: Arc::new(scene),
        bounds,
        meshes,
    })
}
pub struct CameraRig {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub mode: usize,
    pub free: Transform,
}
impl Default for CameraRig {
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: 0.65,
            pitch: 0.54,
            distance: 190.,
            mode: 0,
            free: Transform::default(),
        }
    }
}
#[derive(Resource)]
pub struct Studio {
    pub presets: Vec<PresetMeta>,
    pub selected: usize,
    pub page: usize,
    pub seed: u64,
    pub world: Option<WorldData>,
    load_task: Option<Task<WorldData>>,
    scan_task: Option<Task<(usize, usize, ScanFrame)>>,
    version: usize,
    pub config: ScannerConfig,
    pub sampling: Sampling,
    pub density: Option<f32>,
    pub auto: bool,
    pub controls: Vec<ScannerPose>,
    pub active: usize,
    pub kind: usize,
    pub steps: usize,
    pub path: Vec<ScannerPose>,
    pub frame: usize,
    pub cache: Vec<Option<ScanFrame>>,
    pub running: bool,
    pub speed: f32,
    pub clock: f32,
    pub render: usize,
    pub layers: [bool; 5],
    pub rig: CameraRig,
    pub result_dirty: bool,
    pub scene_dirty: bool,
    pub msg: String,
    pub aim: bool,
    pub show_path: bool,
    pub composite: bool,
    pub edit: Option<String>,
    pub dragging: bool,
    pub scrubbing: bool,
    pub previous: Vec2,
    pub request: bool,
    pub format_ply: bool,
    pub route_seed: u64,
    pub add: bool,
    pub height: f32,
}
impl Studio {
    pub fn new() -> Self {
        let mut presets = PresetStore::discover_all(&home().join("presets")).presets;
        presets.retain(|m| m.id.starts_with("terrains/"));
        presets.sort_by_key(|m| m.name.clone());
        let selected = presets
            .iter()
            .position(|m| m.id == "terrains/residential-city")
            .unwrap_or(0);
        let mut s = Self {
            presets,
            selected,
            page: selected / 7,
            seed: 42,
            world: None,
            load_task: None,
            scan_task: None,
            version: 0,
            config: ScannerConfig::default(),
            sampling: Sampling {
                rays: true,
                ray_budget: 100000,
                ..Sampling::realistic()
            },
            density: Some(4.),
            auto: true,
            controls: vec![],
            active: 0,
            kind: 0,
            steps: 16,
            path: vec![],
            frame: 0,
            cache: vec![],
            running: false,
            speed: 3.,
            clock: 0.,
            render: 0,
            layers: [true; 5],
            rig: default(),
            result_dirty: true,
            scene_dirty: true,
            msg: String::new(),
            aim: true,
            show_path: true,
            composite: true,
            edit: None,
            dragging: false,
            scrubbing: false,
            previous: Vec2::ZERO,
            request: false,
            format_ply: false,
            route_seed: 0,
            add: false,
            height: 30.,
        };
        s.reload();
        s
    }
    pub fn busy(&self) -> bool {
        self.load_task.is_some()
    }
    pub fn reload(&mut self) {
        if self.busy() {
            return;
        }
        let Some(meta) = self.presets.get(self.selected).cloned() else {
            self.msg = "Нет папки presets/terrains".into();
            return;
        };
        let root = home().join("presets");
        let seed = self.seed;
        self.world = None;
        self.active = 0;
        self.frame = 0;
        self.dragging = false;
        self.add = false;
        self.controls.clear();
        self.path.clear();
        self.invalidate();
        self.scene_dirty = true;
        self.msg = "Подготовка сцены…".into();
        self.edit = None;
        self.rig.mode = 0;
        self.render = 0;
        self.load_task = Some(worker(move || load(meta, root, seed)));
    }
    pub fn reset_camera(&mut self) {
        if let Some(w) = &self.world {
            self.rig = CameraRig {
                distance: w.bounds.radius() * 2.55,
                target: w.bounds.center() + Vec3::Y * w.bounds.radius() * 0.31,
                ..default()
            };
        }
    }
    pub fn route(&mut self) {
        let Some(w) = &self.world else { return };
        let b = w.bounds;
        let seed = Seed(self.seed).child(self.route_seed);
        let k = [
            TrajectoryKind::Bezier,
            TrajectoryKind::Polyline,
            TrajectoryKind::Line,
            TrajectoryKind::Orbit,
            TrajectoryKind::Stations,
            TrajectoryKind::Stations,
        ][self.kind];
        self.aim = true;
        self.controls = match self.kind {
            5 => match w.scene.ground_stations(self.steps, 1.7, seed) {
                Ok(v) => v,
                Err(e) => {
                    self.msg = e.into();
                    self.kind = 4;
                    self.route();
                    return;
                }
            },
            3 => lidar_simulator::orbit_trajectory(
                b.center(),
                b.radius() * 1.1,
                b.max.y + self.height,
                self.steps,
            ),
            _ => {
                let n = match self.kind {
                    2 => 2,
                    4 => self.steps,
                    _ => 4,
                };
                let mut v = b.randomized(k, n, seed);
                for pose in &mut v {
                    let mut p = pose.position;
                    p = b.center() + (p - b.center()) * 0.76;
                    p.y = b.max.y + self.height;
                    *pose = ScannerPose::looking_at(p, b.center());
                }
                v
            }
        };
        self.active = 0;
        self.frame = 0;
        self.add = false;
        self.rebuild();
    }
    pub fn rebuild(&mut self) {
        self.path = if self.kind < 3 && self.controls.len() > 1 {
            trajectory::interpolate(&self.controls, self.steps, self.kind == 0)
        } else {
            self.controls.clone()
        };
        if self.aim
            && let Some(w) = &self.world
        {
            for p in &mut self.path {
                *p = ScannerPose::looking_at(p.position, w.bounds.center())
            }
        }
        self.frame = self.frame.min(self.path.len().saturating_sub(1));
        self.invalidate();
    }
    pub fn invalidate(&mut self) {
        self.running = false;
        self.version += 1;
        self.cache.clear();
        self.cache.resize_with(self.path.len(), || None);
        self.request = false;
        self.result_dirty = true;
        self.clock = 0.;
        if self.render == 2 {
            self.render = 0
        }
    }
    pub fn fixed(&self) -> ScannerConfig {
        self.world.as_ref().map_or_else(
            || self.config.clone(),
            |w| w.bounds.plan(&self.path, &self.config, self.auto),
        )
    }
    pub fn seek(&mut self, i: usize) {
        if self.path.is_empty() {
            return;
        }
        self.frame = i.min(self.path.len() - 1);
        self.result_dirty = true;
        self.request = true;
    }
    pub fn play(&mut self) {
        if self.path.is_empty() {
            return;
        }
        if self.running {
            self.running = false;
            return;
        }
        if self.frame + 1 == self.path.len()
            || self.cache.iter().take(self.frame).any(Option::is_none)
        {
            self.seek(0)
        }
        self.composite = true;
        self.running = true;
        self.request = true;
        self.render = 2;
        self.result_dirty = true;
    }
    pub fn tick(&mut self, dt: f32) {
        if let Some(r) = poll(&mut self.load_task) {
            match r {
                Ok(w) => {
                    self.height = (w.bounds.radius() * 0.85).clamp(8., 140.);
                    self.world = Some(w);
                    self.reset_camera();
                    self.route();
                    self.scene_dirty = true;
                    self.msg = "Сцена готова".into()
                }
                Err(e) => self.msg = e,
            }
        }
        if let Some(r) = poll(&mut self.scan_task) {
            match r {
                Ok((v, i, scan)) if v == self.version => {
                    self.cache[i] = Some(scan);
                    self.result_dirty = true;
                    if i == self.frame {
                        self.clock = 0.;
                        self.msg = "Кадр готов".into()
                    }
                }
                Err(e) => {
                    self.running = false;
                    self.request = false;
                    self.msg = e
                }
                _ => {}
            }
        }
        if self.path.is_empty() {
            return;
        }
        if self.cache[self.frame].is_some() {
            self.request = false;
            if self.running {
                self.clock += dt;
                if self.clock >= 1. / self.speed {
                    self.clock = 0.;
                    if self.frame + 1 < self.path.len() {
                        self.seek(self.frame + 1)
                    } else {
                        self.running = false;
                        self.msg = "Проход завершён".into()
                    }
                }
            }
        }
        if self.request
            && self.scan_task.is_none()
            && let Some(w) = &self.world
        {
            let scene = w.scene.clone();
            let v = self.version;
            let i = self.frame;
            let pose = self.path[i];
            let c = w
                .bounds
                .for_frame(pose, &self.fixed(), self.density, self.path.len());
            let sample = self.sampling;
            let seed = Seed(self.seed)
                .with_label("terrain")
                .child(0)
                .with_label("scan")
                .child(0)
                .child(i as u64);
            self.msg = "Сканирование…".into();
            self.scan_task = Some(worker(move || {
                scene
                    .measure(pose, &c, seed, sample)
                    .map(|f| (v, i, f))
                    .map_err(str::to_owned)
            }));
        }
    }
    pub fn result(&self) -> PointCloud {
        if !self.composite {
            return self
                .cache
                .get(self.frame)
                .and_then(Option::as_ref)
                .map(|f| f.cloud.clone())
                .unwrap_or_default();
        }
        let mut acc = ScanAccumulator::new(self.world.as_ref().map_or(0, |w| w.scene.cloud.len()));
        for frame in self.cache.iter().take(self.frame + 1).flatten() {
            acc.add(frame)
        }
        acc.cloud
    }
    pub fn save(&self, plan: bool) -> Result<String, String> {
        if self.path.is_empty() {
            return Err("Нет маршрута".into());
        }
        let dir = if std::env::args().any(|v| v == "--smoke") {
            PathBuf::from("Studio")
        } else {
            home().join("Studio")
        };
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let id = self.presets[self.selected]
            .id
            .trim_start_matches("terrains/");
        let extension = if plan {
            "json"
        } else if self.format_ply {
            "ply"
        } else {
            "xyz"
        };
        let name = format!("{}-{}.{}", id.replace(['/', '\\'], "-"), stamp, extension);
        let file = dir.join(&name);
        if plan {
            let sample = self.sampling;
            let c = &self.config;
            let poses: Vec<_> = self
                .path
                .iter()
                .map(|p| (p.position.to_array(), p.rotation.to_array()))
                .collect();
            let data = serde_json::json!({
                "seed":self.seed,"terrains":1,"validation":0.0,"weights":{(id):1},"shots":["studio"],
                "frames":poses.len(),"rays":sample.rays,"density":self.density,"step":c.sample_step,
                "auto_fov":self.auto,"hfov":c.horizontal_fov.to_degrees().round(),"vfov":c.vertical_fov.to_degrees().round(),
                "noise":c.noise_probability,"extent":c.noise_extent,"transmission":sample.transmission,"budget":sample.ray_budget,
                "voxel":0.0,"studio":{"poses":poses,"sphere":sample.sphere,"scatter":sample.scatter,"reflection":sample.reflection}
            });
            std::fs::write(
                file,
                serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
        } else {
            let mut cloud = self.result();
            if cloud.is_empty() {
                return Err("Сначала снимите кадр или запустите проход".into());
            }
            if !self.format_ply {
                // The XYZ writer swaps Y/Z. Terrain coordinates additionally
                // reverse the scanner Z axis to match Runner's world frame.
                for point in &mut cloud.points {
                    point.position.z = -point.position.z;
                }
            }
            lidar_simulator::demo::export_scan(&cloud, file).map_err(|e| e.to_string())?;
        }
        Ok(format!("Studio / {name}"))
    }
}
