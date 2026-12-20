use lidar_simulator::demo::{DemoOptions, run, run_headless};
use lidar_simulator::trajectory::TrajectoryKind;

mod editor;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().len() == 1
        || std::env::args().any(|arg| arg == "--editor" || arg == "--smoke")
    {
        editor::run();
        return Ok(());
    }
    let mut spherical_position = None;
    let mut options = DemoOptions::default();
    let mut headless = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--spherical" {
            let mut coordinate = || -> Result<f32, Box<dyn std::error::Error>> {
                let value = args
                    .next()
                    .ok_or("--spherical: ожидаются координаты X Y Z")?;
                let value: f32 = value.parse()?;
                if !value.is_finite() {
                    return Err("--spherical: координаты должны быть конечными".into());
                }
                Ok(value)
            };
            spherical_position = Some(bevy::prelude::Vec3::new(
                coordinate()?,
                coordinate()?,
                coordinate()?,
            ));
            continue;
        }
        if arg == "--headless" {
            headless = true;
            continue;
        }
        if arg == "--fixed-fov" {
            options.auto_fov = false;
            continue;
        }
        if arg == "--sphere" {
            options.sampling.sphere = true;
            continue;
        }
        if arg == "--rays" {
            options.sampling.rays = true;
            continue;
        }
        if arg == "--list" {
            let selector = lidar_simulator::demo::preset_selector();
            let store = generation_core::presets::PresetStore::discover_all(&selector.presets_root);
            for preset in &store.presets {
                println!("{} · {}", preset.id, preset.name);
            }
            return Ok(());
        }
        if arg == "--help" || arg == "-h" {
            println!(
                "lidar-simulator [--editor | --headless | --spherical X Y Z] [--list] [--preset buildings/cabin]\n  [--trajectory orbit|line|polyline|bezier|stations] [--fixed-fov] [--source-step 0.3]\n  [--sphere] [--rays] [--density 8 | --scan-step 0.25] [--hfov 90 --vfov 70]\n  [--transmission 0.28] [--noise-probability 0.004] [--noise-extent 1.2]\n  [--frames 24] [--seed 12648430] [--output assets/export/scan.xyz]\nШаг сканера задаётся на плоскости в 10 м от камеры. Ctrl+S: выбор пресетов."
            );
            return Ok(());
        }
        if ![
            "--density",
            "--hfov",
            "--vfov",
            "--transmission",
            "--source-step",
            "--scan-step",
            "--noise-probability",
            "--noise-extent",
            "--frames",
            "--seed",
            "--output",
            "--preset",
            "--trajectory",
        ]
        .contains(&arg.as_str())
        {
            return Err(format!("Неизвестный аргумент: {arg}; используйте --help").into());
        }
        let value = args
            .next()
            .ok_or_else(|| format!("Нужно значение для {arg}"))?;
        match arg.as_str() {
            "--source-step" => options.source_step = value.parse()?,
            "--scan-step" => {
                options.density = None;
                options.scanner.sample_step = value.parse()?
            }
            "--density" => options.density = Some(value.parse()?),
            "--transmission" => options.sampling.transmission = value.parse()?,
            "--hfov" => {
                options.auto_fov = false;
                options.scanner.horizontal_fov = value.parse::<f32>()?.to_radians()
            }
            "--vfov" => {
                options.auto_fov = false;
                options.scanner.vertical_fov = value.parse::<f32>()?.to_radians()
            }
            "--noise-probability" => options.scanner.noise_probability = value.parse()?,
            "--noise-extent" => options.scanner.noise_extent = value.parse()?,
            "--frames" => options.frames = value.parse()?,
            "--seed" => options.seed = value.parse::<u64>()?.into(),
            "--output" => options.output = value,
            "--preset" => options.preset = Some(value),
            "--trajectory" => {
                options.trajectory = match value.as_str() {
                    "orbit" => TrajectoryKind::Orbit,
                    "line" => TrajectoryKind::Line,
                    "polyline" => TrajectoryKind::Polyline,
                    "bezier" => TrajectoryKind::Bezier,
                    "stations" => TrajectoryKind::Stations,
                    _ => return Err("Неизвестная траектория".into()),
                }
            }
            _ => unreachable!(),
        }
    }
    if let Some(position) = spherical_position {
        lidar_simulator::demo::run_spherical(options, position)?;
    } else if headless {
        run_headless(options)?;
    } else {
        run(options)?;
    }
    Ok(())
}
