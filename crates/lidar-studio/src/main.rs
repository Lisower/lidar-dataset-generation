#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use bevy::prelude::*;
use generation_core::{PointClass, PointCloud, PointCloudRenderPlugin, Seed};
use lidar_simulator::{Sampling, ScanScene, ScannerConfig, ScannerPose};
mod input;
mod model;
mod ui;
mod view;
use model::*;
fn rgb(c: u32) -> Color {
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
fn main() {
    let mut assets = bevy_utils::asset_plugin!("../buildings-generator/assets");
    let bundled = home().join("buildings-generator/assets");
    if bundled.is_dir() {
        assets.file_path = bundled.to_string_lossy().into_owned()
    }
    let mut window = Window {
        title: "LiDAR Studio".into(),
        resolution: (1440, 900).into(),
        ..default()
    };
    window.resize_constraints.min_width = 1000.;
    window.resize_constraints.min_height = 650.;
    let mut app = App::new();
    app.insert_resource(Studio::new())
        .insert_resource(ClearColor(rgb(0x122432)))
        .insert_resource(view::Counts(0, 0))
        .add_plugins((
            DefaultPlugins.set(assets).set(WindowPlugin {
                primary_window: Some(window),
                ..default()
            }),
            PointCloudRenderPlugin,
        ))
        .add_systems(Startup, |mut cmd: Commands| {
            cmd.spawn((
                Camera3d::default(),
                Transform::from_xyz(85., 105., 140.).looking_at(Vec3::ZERO, Vec3::Y),
            ));
        })
        .add_systems(
            Update,
            (
                input::events,
                advance,
                view::camera,
                view::refresh,
                view::gizmos,
                ui::draw,
            )
                .chain(),
        );
    if std::env::args().any(|a| a == "--smoke") {
        app.add_systems(
            Update,
            (
                smoke.after(ui::draw),
                finish.run_if(resource_exists::<Finishing>),
            ),
        );
    }
    app.run();
}
fn advance(mut s: ResMut<Studio>, time: Res<Time>) {
    s.tick(time.delta_secs())
}

fn smoke(mut s: ResMut<Studio>, mut cmd: Commands, mut step: Local<usize>) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    if s.world.is_none() {
        if !s.busy() {
            panic!("{}", s.msg)
        }
        return;
    }
    *step += 1;
    match *step {
        170 => {
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk("studio-scene.png"));
        }
        190 => {
            s.steps = 5;
            s.rebuild();
            s.speed = 12.;
            s.play();
        }
        191.. if !s.running && s.cache.iter().all(Option::is_some) => {
            if *step < 240 {
                return;
            }
            s.save(true).unwrap();
            s.save(false).unwrap();
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk("studio-scan.png"));
            *step = 0;
            cmd.insert_resource(Finishing(0));
        }
        _ => {}
    }
}
#[derive(Resource)]
struct Finishing(u32);
fn finish(mut state: ResMut<Finishing>, mut exit: MessageWriter<AppExit>) {
    state.0 += 1;
    if state.0 == 15 {
        exit.write(AppExit::Success);
    }
}
