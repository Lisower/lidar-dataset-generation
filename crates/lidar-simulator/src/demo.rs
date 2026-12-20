//! Интерактивная демонстрация и пакетный экспорт без графического окна.
use crate::trajectory::{SceneBounds, TrajectoryKind};
use crate::{ScanAccumulator, ScanFrame, ScanScene, ScannerConfig, ScannerPose};
use bevy::prelude::*;
use bevy_utils::cameras::{CameraPlugin, MainCamera, OrbitCamera};
use bevy_utils::preset_selector::PresetSelectorPlugin;
use buildings_generator::{Building, BuildingConfig};
use generation_core::{
    PointClass, PointCloud, PointCloudRenderPlugin, PointCloudTag, Seed,
    point_clouds::visual::{ATTRIBUTE_POINT_SIZE, point_cloud_mesh},
};
use generation_core::{UiModalOpen, general::RegenerationRequest, presets::PresetStore};
use rand::RngExt;
use std::{
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct DemoOptions {
    pub seed: Seed,
    pub source_step: f32,
    pub scanner: ScannerConfig,
    pub frames: usize,
    pub output: String,
    /// Полный id: buildings/cabin, plants/fir и т.д.
    pub preset: Option<String>,
    pub trajectory: TrajectoryKind,
    pub auto_fov: bool,
    pub density: Option<f32>,
    pub sampling: crate::Sampling,
}

impl Default for DemoOptions {
    fn default() -> Self {
        Self {
            seed: Seed::default(),
            source_step: 0.3,
            scanner: ScannerConfig::default(),
            frames: 24,
            output: "assets/export/scan.xyz".into(),
            preset: None,
            trajectory: TrajectoryKind::Orbit,
            auto_fov: true,
            density: Some(8.),
            sampling: crate::Sampling::realistic(),
        }
    }
}

#[derive(Resource)]
struct Demo {
    options: DemoOptions,
    scene: ScanScene,
    bounds: SceneBounds,
    preset_label: String,
    active_scanner: ScannerConfig,
    fixed: ScannerConfig,
    path: Vec<ScannerPose>,
    keys: Vec<ScannerPose>,
    index: usize,
    pose: ScannerPose,
    frame: ScanFrame,
    accumulated: ScanAccumulator,
    cumulative: bool,
    show_context: bool,
    running: bool,
    timer: Timer,
    status: String,
}

impl Demo {
    #[cfg(test)]
    fn new(options: DemoOptions) -> Self {
        Self::from_store(options, None).unwrap()
    }

    fn from_store(options: DemoOptions, store: Option<&PresetStore>) -> Result<Self, String> {
        let meta = if let Some(store) = store {
            if let Some(id) = &options.preset {
                Some(
                    store
                        .meta(id)
                        .ok_or_else(|| format!("Неизвестный пресет: {id}"))?,
                )
            } else {
                let mut choices: Vec<_> = store
                    .presets
                    .iter()
                    .filter(|p| store.selected.contains(&p.id))
                    .collect();
                choices.sort_by(|a, b| a.id.cmp(&b.id));
                if choices.is_empty() {
                    return Err("Выберите объекты в Ctrl+S".into());
                }
                let mut rng = options.seed.with_label("scan-source").rng();
                Some(choices[rng.random_range(0..choices.len())])
            }
        } else {
            None
        };
        let (scene, preset_label) = if let Some(meta) = meta {
            (
                crate::sources::from_preset(
                    meta,
                    &store.unwrap().root,
                    options.seed,
                    options.source_step,
                )?,
                meta.id.clone(),
            )
        } else {
            let building = Building::generate(&BuildingConfig {
                seed: options.seed,
                point_step: options.source_step,
                wall_point_step: options.source_step,
                point_jitter: 0.0,
                ..default()
            });
            (ScanScene::from_building(&building), "building".into())
        };
        let bounds = scene.bounds().ok_or("Пустая сцена")?;
        let path = bounds.randomized(options.trajectory, options.frames, options.seed);
        let pose = path[0];
        let fixed = bounds.plan(&path, &options.scanner, options.auto_fov);
        let active_scanner = bounds.for_frame(pose, &fixed, options.density, 1);
        let frame = scene.measure(
            pose,
            &active_scanner,
            options.seed.child(0),
            options.sampling,
        )?;
        let mut accumulated = ScanAccumulator::new(scene.cloud.len());
        accumulated.add(&frame);
        Ok(Self {
            options,
            bounds,
            preset_label,
            active_scanner,
            fixed,
            scene,
            path,
            keys: Vec::new(),
            index: 0,
            pose,
            frame,
            accumulated,
            cumulative: false,
            show_context: true,
            running: false,
            timer: Timer::from_seconds(0.5, TimerMode::Repeating),
            status: String::new(),
        })
    }

    fn capture(&mut self, pose: ScannerPose, reset: bool) {
        self.status.clear();
        if reset {
            self.accumulated = ScanAccumulator::new(self.scene.cloud.len());
        }
        self.pose = pose;
        if reset {
            self.fixed = self
                .bounds
                .plan(&self.path, &self.options.scanner, self.options.auto_fov);
        }
        let n = if self.cumulative || self.running {
            self.path.len()
        } else {
            1
        };
        self.active_scanner = self
            .bounds
            .for_frame(pose, &self.fixed, self.options.density, n);
        self.frame = self
            .scene
            .measure(
                pose,
                &self.active_scanner,
                self.options.seed.child(self.accumulated.frames as u64),
                self.options.sampling,
            )
            .expect("validated options");
        self.accumulated.add(&self.frame);
    }

    fn result(&self) -> &PointCloud {
        if self.cumulative {
            &self.accumulated.cloud
        } else {
            &self.frame.cloud
        }
    }

    fn mesh(&self) -> Mesh {
        if !self.show_context {
            return point_cloud_mesh(self.result());
        }
        // Cap only the grey preview. Measured returns and exports retain their resolution.
        let stride = self.scene.cloud.len().div_ceil(250_000).max(1);
        let mut mesh = point_cloud_mesh(&PointCloud::default());
        let mut positions = Vec::new();
        let mut colors = Vec::new();
        let mut sizes = Vec::new();
        for (i, point) in self.scene.cloud.points.iter().enumerate().step_by(stride) {
            let seen = if self.cumulative {
                self.accumulated.seen[i]
            } else {
                self.frame.source_indices.binary_search(&i).is_ok()
            };
            if seen {
                continue;
            }
            positions.push(point.position.to_array());
            colors.push([0.38, 0.40, 0.43, 1.]);
            sizes.push(point.class.point_size());
        }
        for point in &self.result().points {
            positions.push(point.position.to_array());
            let c = point.class.color().to_srgba();
            colors.push([c.red, c.green, c.blue, 1.]);
            sizes.push(point.class.point_size());
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        mesh.insert_attribute(ATTRIBUTE_POINT_SIZE, sizes);
        mesh
    }
}

pub fn validate_options(options: &DemoOptions) -> Result<(), &'static str> {
    options.scanner.validate()?;
    options.sampling.validate()?;
    if options
        .density
        .is_some_and(|d| !d.is_finite() || !(0.01..=10000.).contains(&d))
    {
        return Err("Плотность от 0.01 до 10000 точек/м²");
    }
    if !options.source_step.is_finite() || options.source_step < 0.02 {
        return Err("source-step должен быть не меньше 0.02 м");
    }
    if !(1..=10000).contains(&options.frames) {
        return Err("frames должен быть от 1 до 10000");
    }
    if !matches!(
        Path::new(&options.output)
            .extension()
            .and_then(|s| s.to_str()),
        Some("xyz" | "ply")
    ) {
        return Err("output должен иметь расширение .xyz или .ply");
    }
    Ok(())
}

pub fn preset_selector() -> PresetSelectorPlugin {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let roots = generation_core::presets::resolve_data_roots(
        "",
        manifest.join("../..").join("presets"),
        manifest.join("settings"),
    );
    PresetSelectorPlugin {
        category: "",
        presets_root: roots.presets_root,
        settings_dir: roots.settings_dir.join("lidar-simulator"),
    }
}

/// Экспорт скана: `.xyz` пишется в Z-up (Y и Z меняются местами),
/// `.ply` оставлен для существующих сценариев в координатах сканера (Y-up).
pub fn export_scan(cloud: &PointCloud, path: impl AsRef<Path>) -> std::io::Result<()> {
    let path = path.as_ref();
    match path.extension().and_then(|s| s.to_str()) {
        Some("xyz") => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?
            }
            let mut out = BufWriter::new(std::fs::File::create(path)?);
            for point in &cloud.points {
                let p = point.position;
                writeln!(out, "{} {} {} {}", point.class.code(), p.x, p.z, p.y)?;
            }
            out.flush()
        }
        Some("ply") => export_ply(cloud, path),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Ожидается .xyz или .ply",
        )),
    }
}

fn regenerate_selected(
    mut requests: MessageReader<RegenerationRequest>,
    store: Res<PresetStore>,
    mut demo: ResMut<Demo>,
    mut orbit: ResMut<OrbitCamera>,
) {
    if requests.read().count() == 0 {
        return;
    }
    let mut options = demo.options.clone();
    options.preset = None;
    match Demo::from_store(options, Some(&store)) {
        Ok(mut next) => {
            next.show_context = demo.show_context;
            orbit.focus = next.bounds.center();
            orbit.radius = next.bounds.radius() * 2.8;
            *demo = next;
        }
        Err(error) => demo.status = error,
    }
}

/// Только измеренные точки, без серого контекста. Класс LowNoise = 7.
pub fn export_ply(cloud: &PointCloud, path: impl AsRef<Path>) -> std::io::Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let mut out = BufWriter::new(std::fs::File::create(path)?);
    writeln!(
        out,
        "ply\nformat ascii 1.0\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\nproperty uchar classification\nend_header",
        cloud.len()
    )?;
    for point in &cloud.points {
        let class = point.class.code();
        writeln!(
            out,
            "{} {} {} {}",
            point.position.x, point.position.y, point.position.z, class
        )?;
    }
    out.flush()
}

pub fn run_spherical(
    options: DemoOptions,
    position: Vec3,
) -> Result<(), Box<dyn std::error::Error>> {
    validate_options(&options)?;
    let selector = preset_selector();
    let mut store = PresetStore::discover_all(&selector.presets_root);
    store.load_selection(&selector.settings_dir);
    let demo = Demo::from_store(options, Some(&store))?;
    let frame = demo.scene.measure(
        ScannerPose {
            position,
            rotation: Quat::IDENTITY,
        },
        &demo.options.scanner,
        demo.options.seed.child(0),
        crate::Sampling {
            sphere: true,
            ..demo.options.sampling
        },
    )?;
    export_scan(&frame.cloud, &demo.options.output)?;
    Ok(())
}

pub fn run_headless(options: DemoOptions) -> Result<(), Box<dyn std::error::Error>> {
    validate_options(&options)?;
    let selector = preset_selector();
    let mut store = PresetStore::discover_all(&selector.presets_root);
    store.load_selection(&selector.settings_dir);
    let mut demo = Demo::from_store(options, Some(&store))?;
    demo.cumulative = true;
    if demo.path.len() > 1 {
        demo.accumulated = demo.scene.measure_path(
            &demo.path,
            &demo.fixed,
            demo.options.density,
            demo.options.sampling,
            demo.options.seed,
        )?;
    }
    export_scan(&demo.accumulated.cloud, &demo.options.output)?;
    println!(
        "Кадров: {}, исходных точек: {}, увидено: {}, итог с Low Noise: {}. Файл: {}",
        demo.accumulated.frames,
        demo.scene.cloud.len(),
        demo.accumulated
            .cloud
            .points
            .iter()
            .filter(|p| p.class != PointClass::LowNoise)
            .count(),
        demo.accumulated.cloud.len(),
        demo.options.output
    );
    Ok(())
}

pub fn run(options: DemoOptions) -> Result<(), Box<dyn std::error::Error>> {
    validate_options(&options)?;
    let selector = preset_selector();
    let mut store = PresetStore::discover_all(&selector.presets_root);
    store.load_selection(&selector.settings_dir);
    let demo = Demo::from_store(options, Some(&store))?;
    let focus = demo.bounds.center();
    let radius = demo.bounds.radius() * 2.8;
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.025, 0.035, 0.05)))
        .insert_resource(demo)
        .add_message::<RegenerationRequest>()
        .add_plugins((
            DefaultPlugins.set(bevy_utils::asset_plugin!("../buildings-generator/assets")),
            PointCloudRenderPlugin,
            CameraPlugin::new(focus, radius),
            selector,
        ))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (controls, regenerate_selected, refresh, draw_scanner).chain(),
        )
        .run();
    Ok(())
}

#[derive(Component)]
struct CloudView;
#[derive(Component)]
struct Info;

fn setup(
    mut commands: Commands,
    demo: Res<Demo>,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<AssetServer>,
) {
    commands.spawn((
        CloudView,
        Mesh3d(meshes.add(demo.mesh())),
        PointCloudTag,
        Visibility::default(),
    ));
    commands.spawn((
        Info,
        Text::new(""),
        TextFont {
            font: assets.load("fonts/Roboto-Regular.ttf").into(),
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(14.0),
            top: Val::Px(14.0),
            ..default()
        },
    ));
}

fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut demo: ResMut<Demo>,
    camera: Query<&Transform, With<MainCamera>>,
    ui: Res<UiModalOpen>,
    store: Res<PresetStore>,
    mut orbit: ResMut<OrbitCamera>,
) {
    if ui.0 {
        return;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        let mut options = demo.options.clone();
        if !keys.pressed(KeyCode::ShiftLeft) && !keys.pressed(KeyCode::ShiftRight) {
            options.seed = Seed::from_entropy();
        }
        let show_context = demo.show_context;
        match Demo::from_store(options, Some(&store)) {
            Ok(mut next) => {
                next.show_context = show_context;
                orbit.focus = next.bounds.center();
                orbit.radius = next.bounds.radius() * 2.8;
                *demo = next;
            }
            Err(error) => demo.status = error,
        }
    }
    let mut recapture = false;
    use TrajectoryKind::*;
    let mut rebuild = false;
    if keys.just_pressed(KeyCode::KeyL) {
        demo.options.trajectory = match demo.options.trajectory {
            Orbit => Line,
            Line => Polyline,
            Polyline => Bezier,
            Bezier => Stations,
            Stations => Orbit,
        };
        rebuild = true;
    }
    if keys.just_pressed(KeyCode::Insert)
        && let Ok(cam) = camera.single()
    {
        demo.keys.push(ScannerPose {
            position: cam.translation,
            rotation: cam.rotation,
        });
        if !matches!(demo.options.trajectory, Polyline | Bezier | Stations) {
            demo.options.trajectory = Stations
        }
        rebuild = true;
    }
    if keys.just_pressed(KeyCode::Backspace) {
        demo.keys.pop();
        rebuild = true
    }
    for (key, delta) in [(KeyCode::Minus, -1), (KeyCode::Equal, 1)] {
        if keys.just_pressed(key) {
            demo.options.frames = demo
                .options
                .frames
                .saturating_add_signed(delta)
                .clamp(1, 10000);
            rebuild = true
        }
    }
    if rebuild {
        demo.path = match demo.options.trajectory {
            Stations if !demo.keys.is_empty() => demo.keys.clone(),
            Polyline | Bezier if !demo.keys.is_empty() => crate::trajectory::interpolate(
                &demo.keys,
                demo.options.frames,
                demo.options.trajectory == Bezier,
            ),
            k => demo
                .bounds
                .randomized(k, demo.options.frames, demo.options.seed),
        };
        demo.index = 0;
        demo.pose = demo.path[0];
        recapture = true;
    }
    if keys.just_pressed(KeyCode::KeyB) {
        demo.options.sampling.rays = !demo.options.sampling.rays;
        recapture = true
    }
    if keys.just_pressed(KeyCode::KeyO) {
        demo.options.sampling.sphere = !demo.options.sampling.sphere;
        recapture = true
    }
    for (key, delta) in [(KeyCode::Comma, -5.), (KeyCode::Period, 5.)] {
        if keys.just_pressed(key) {
            demo.options.auto_fov = false;
            let c = &mut demo.options.scanner;
            let angle = if keys.pressed(KeyCode::ShiftLeft) {
                &mut c.vertical_fov
            } else {
                &mut c.horizontal_fov
            };
            *angle = (angle.to_degrees() + delta).clamp(5., 175.).to_radians();
            recapture = true;
        }
    }
    if keys.just_pressed(KeyCode::KeyI) {
        demo.options.density = if demo.options.density.is_some() {
            None
        } else {
            Some(8.)
        };
        recapture = true
    }
    if keys.just_pressed(KeyCode::KeyF) {
        demo.options.auto_fov = !demo.options.auto_fov;
        recapture = true;
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        if let Some(d) = &mut demo.options.density {
            *d = (*d * 1.5).min(10000.)
        } else {
            demo.options.scanner.sample_step = (demo.options.scanner.sample_step / 1.25).max(0.02);
        }
        recapture = true;
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        if let Some(d) = &mut demo.options.density {
            *d = (*d / 1.5).max(0.01)
        } else {
            demo.options.scanner.sample_step = (demo.options.scanner.sample_step * 1.25).min(5.0);
        }
        recapture = true;
    }
    if keys.just_pressed(KeyCode::KeyN) {
        demo.options.scanner.noise_probability = if demo.options.scanner.noise_probability > 0.0 {
            0.0
        } else {
            0.004
        };
        recapture = true;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowRight) {
        let count = demo.path.len();
        demo.index = if keys.just_pressed(KeyCode::ArrowRight) {
            (demo.index + 1) % count
        } else {
            (demo.index + count - 1) % count
        };
        demo.pose = demo.path[demo.index];
        recapture = true;
    }
    if keys.just_pressed(KeyCode::Space) {
        if let Ok(camera) = camera.single() {
            demo.pose = ScannerPose {
                position: camera.translation,
                rotation: camera.rotation,
            };
            recapture = true;
        }
    }
    if keys.just_pressed(KeyCode::KeyC) {
        recapture = true;
    }
    if recapture {
        demo.running = false;
        demo.cumulative = false;
        let pose = demo.pose;
        demo.capture(pose, true);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        demo.index = 0;
        demo.cumulative = true;
        demo.running = demo.path.len() > 1;
        demo.timer.reset();
        let pose = demo.path[0];
        demo.capture(pose, true);
    }
    if keys.just_pressed(KeyCode::KeyP)
        && demo.accumulated.frames > 0
        && demo.index + 1 < demo.path.len()
    {
        demo.running = !demo.running;
        demo.cumulative = true;
    }
    if keys.just_pressed(KeyCode::KeyM) {
        demo.cumulative = !demo.cumulative;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        demo.show_context = !demo.show_context;
    }
    // Не трогаем ResMut при простом осмотре: меш не перестраивается каждый кадр.
    let advance = demo.running
        && demo
            .bypass_change_detection()
            .timer
            .tick(time.delta())
            .just_finished();
    if advance {
        demo.index += 1;
        let pose = demo.path[demo.index];
        demo.capture(pose, false);
        if demo.index + 1 == demo.path.len() {
            demo.running = false;
        }
    }
    if keys.just_pressed(KeyCode::KeyX) {
        demo.status = match export_scan(demo.result(), &demo.options.output) {
            Ok(()) => format!("Сохранено: {}", demo.options.output),
            Err(error) => format!("Ошибка сохранения: {error}"),
        };
    }
}

fn refresh(
    demo: Res<Demo>,
    cloud: Query<&Mesh3d, With<CloudView>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut text: Query<&mut Text, With<Info>>,
) {
    if !demo.is_changed() {
        return;
    }
    if let Ok(handle) = cloud.single() {
        if let Some(mut mesh) = meshes.get_mut(&handle.0) {
            *mesh = demo.mesh();
        }
    }
    if let Ok(mut text) = text.single_mut() {
        text.0 = format!(
            "LiDAR · seed {} · ракурс {}/{}\nИсходное облако: {} · шаг отдельных объектов {:.2} м\nШаг в плоскости 10 м: {:.2} м · Low Noise: {:.1}%\nРежим: {} · кадров накоплено: {}\nТочек в результате: {} · шумовых: {}\nОтображение: {} · высота сканера {:.1} м\n\nОтсканированные — цвет класса · серые — не отсканированы · Low Noise — цвет класса\n←/→ ракурс · Space кадр из камеры · T траектория · P пауза\nV всё/отсканированное · M кадр/накопление · C сброс\n[/] шаг · N шум · X сохранить XYZ/PLY\nR новый объект · Shift+R повтор · Tab камера · мышь вращение/зум\nCtrl+S пресеты · L маршрут · F авто-FOV · ,/. угол (Shift вертикаль)\nIns добавить камеру · Backspace убрать · −/+ кадров · опорных {}\nO сфера {} · B лучи {} · I автошаг · цель {} т/м²\n{} · {:?} · авто-FOV {} · {:.1}° × {:.1}°\n{}",
            demo.options.seed,
            demo.index + 1,
            demo.path.len(),
            demo.scene.cloud.len(),
            demo.options.source_step,
            demo.active_scanner.sample_step,
            demo.active_scanner.noise_probability * 100.0,
            if demo.cumulative {
                "накопление"
            } else {
                "один кадр"
            },
            demo.accumulated.frames,
            demo.result().len(),
            demo.result()
                .points
                .iter()
                .filter(|p| p.class == PointClass::LowNoise)
                .count(),
            if demo.show_context {
                "всё облако"
            } else {
                "только отсканированное"
            },
            demo.pose.position.y,
            demo.keys.len(),
            demo.options.sampling.sphere,
            demo.options.sampling.rays,
            demo.options
                .density
                .map_or("—".into(), |v| format!("{v:.2}")),
            demo.preset_label,
            demo.options.trajectory,
            demo.options.auto_fov,
            demo.active_scanner.horizontal_fov.to_degrees(),
            demo.active_scanner.vertical_fov.to_degrees(),
            demo.status
        );
    }
}

fn draw_scanner(demo: Res<Demo>, mut gizmos: Gizmos) {
    let color = Color::srgb(0.1, 0.85, 1.0);
    let segments = if demo.options.trajectory == TrajectoryKind::Orbit {
        demo.path.len()
    } else {
        demo.path.len().saturating_sub(1)
    };
    for i in 0..segments {
        gizmos.line(
            demo.path[i].position,
            demo.path[(i + 1) % demo.path.len()].position,
            Color::srgb(0.15, 0.3, 0.4),
        );
    }
    let pose = demo.pose;
    if demo.options.sampling.sphere {
        gizmos.sphere(Isometry3d::from_translation(pose.position), 1., color);
        return;
    }
    let h = (demo.active_scanner.horizontal_fov * 0.5).tan() * 3.0;
    let v = (demo.active_scanner.vertical_fov * 0.5).tan() * 3.0;
    let corners = [
        Vec3::new(-h, -v, -3.0),
        Vec3::new(h, -v, -3.0),
        Vec3::new(h, v, -3.0),
        Vec3::new(-h, v, -3.0),
    ]
    .map(|p| pose.position + pose.rotation * p);
    for i in 0..4 {
        gizmos.line(pose.position, corners[i], color);
        gizmos.line(corners[i], corners[(i + 1) % 4], color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn point_mesh_keeps_gray_context_and_appends_noise() {
        let demo = Demo::new(DemoOptions {
            source_step: 0.3,
            scanner: ScannerConfig {
                noise_probability: 1.0,
                ..default()
            },
            ..default()
        });
        let mesh = demo.mesh();
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing vertex colors");
        };
        let Some(VertexAttributeValues::Float32(sizes)) = mesh.attribute(ATTRIBUTE_POINT_SIZE)
        else {
            panic!("missing point sizes");
        };
        let captured = demo.frame.source_indices.len();
        assert!(captured > 0 && captured < demo.scene.cloud.len());
        assert_eq!(mesh.count_vertices(), demo.scene.cloud.len() + captured);
        assert_eq!(sizes.len(), mesh.count_vertices());
        let low_noise_size = PointClass::LowNoise.point_size();
        assert_eq!(
            sizes.iter().filter(|&&size| size == low_noise_size).count(),
            captured
        );
        assert!(low_noise_size >= 2.0 * PointClass::Building.point_size());
        assert_eq!(
            colors
                .iter()
                .filter(|&&c| c == [0.38, 0.40, 0.43, 1.0])
                .count(),
            demo.scene.cloud.len() - captured
        );
        assert_eq!(
            colors
                .iter()
                .filter(|&&c| {
                    let color = PointClass::LowNoise.color().to_srgba();
                    c == [color.red, color.green, color.blue, 1.0]
                })
                .count(),
            captured
        );
    }

    #[test]
    fn xyz_export_swaps_y_and_z_for_z_up() {
        let mut cloud = PointCloud::new(PointClass::Building);
        cloud.push(Vec3::new(1.0, 2.0, 3.0));
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/scanner-tests/axis-swap.xyz");
        let _ = std::fs::remove_file(&path);
        export_scan(&cloud, &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "6 1 3 2\n");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn scan_only_mesh_matches_single_frame_and_accumulated_result() {
        let mut demo = Demo::new(DemoOptions {
            source_step: 0.3,
            scanner: ScannerConfig {
                noise_probability: 1.0,
                ..default()
            },
            ..default()
        });
        demo.show_context = false;
        let check = |demo: &Demo| {
            let mesh = demo.mesh();
            let Some(VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("missing positions");
            };
            let expected: Vec<_> = demo.result().positions().map(|p| p.to_array()).collect();
            assert_eq!(positions, &expected);
            let Some(VertexAttributeValues::Float32x4(colors)) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                panic!("missing colors");
            };
            assert!(!colors.contains(&[0.38, 0.40, 0.43, 1.0]));
            assert_eq!(
                colors
                    .iter()
                    .filter(|&&c| {
                        let color = PointClass::LowNoise.color().to_srgba();
                        c == [color.red, color.green, color.blue, 1.0]
                    })
                    .count(),
                demo.result()
                    .points
                    .iter()
                    .filter(|p| p.class == PointClass::LowNoise)
                    .count()
            );
        };
        check(&demo);
        let first = demo.frame.cloud.clone();
        demo.capture(demo.path[demo.path.len() / 2], false);
        demo.cumulative = true;
        assert!(demo.result().len() > first.len());
        check(&demo);
        let accumulated = demo.result().clone();
        demo.show_context = true;
        assert!(demo.mesh().count_vertices() > accumulated.len());
        assert_eq!(demo.result(), &accumulated);
        demo.show_context = false;
        demo.cumulative = false;
        check(&demo);
    }
}
