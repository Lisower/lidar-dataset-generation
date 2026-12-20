//! Сканирование плотных облаков: поле зрения, затенение геометрией, шаг и шум.
//! Все координаты API — мировые, Y вверх. Рендеринг для расчётов не нужен.

pub mod demo;
mod occlusion;
pub use occlusion::Surface;
mod measurement;
pub use measurement::*;
pub mod sources;
pub mod trajectory;

use std::collections::HashMap;

use bevy::prelude::*;
use buildings_generator::{Building, generation::Part};
use generation_core::{Point, PointClass, PointCloud, Seed};
use rand::RngExt;

use occlusion::Occlusion;

/// Независимые от плотности генератора параметры измерения.
#[derive(Clone, Debug)]
pub struct ScannerConfig {
    /// Шаг на плоскости камеры в 10 м от сканера, м.
    /// Проекция перспективная: плотность падает с дальностью и углом падения.
    pub sample_step: f32,
    pub horizontal_fov: f32,
    pub vertical_fov: f32,
    pub min_range: f32,
    pub max_range: f32,
    /// Вероятность ДОБАВИТЬ шумовую точку к каждому принятому отсчёту.
    pub noise_probability: f32,
    /// Максимальное смещение по каждой локальной оси камеры, м.
    pub noise_extent: f32,
    /// Допуск к поверхности, м (для численных ошибок и jitter генератора).
    pub surface_tolerance: f32,
}

impl Default for ScannerConfig {
    fn default() -> Self {
        Self {
            sample_step: 0.25,
            horizontal_fov: 90.0_f32.to_radians(),
            vertical_fov: 70.0_f32.to_radians(),
            min_range: 0.1,
            max_range: 150.0,
            noise_probability: 0.004,
            noise_extent: 1.2,
            surface_tolerance: 0.005,
        }
    }
}

impl ScannerConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !self.sample_step.is_finite() || self.sample_step <= 0.0 {
            return Err("sample_step должен быть конечным и положительным");
        }
        for angle in [self.horizontal_fov, self.vertical_fov] {
            if !angle.is_finite() || angle <= 0.0 || angle >= std::f32::consts::PI {
                return Err("поле зрения должно быть между 0 и PI");
            }
        }
        if !self.min_range.is_finite()
            || !self.max_range.is_finite()
            || self.min_range < 0.0
            || self.max_range <= self.min_range
        {
            return Err("некорректный диапазон дальности");
        }
        if !self.noise_probability.is_finite() || !(0.0..=1.0).contains(&self.noise_probability) {
            return Err("вероятность шума должна быть от 0 до 1");
        }
        if [self.noise_extent, self.surface_tolerance]
            .iter()
            .any(|v| !v.is_finite() || *v < 0.0)
        {
            return Err("амплитуда шума и допуск должны быть конечными и неотрицательными");
        }
        Ok(())
    }
}

/// Положение и ориентация сканера, локальный взгляд вдоль -Z.
#[derive(Clone, Copy, Debug)]
pub struct ScannerPose {
    pub position: Vec3,
    pub rotation: Quat,
}

impl ScannerPose {
    pub fn looking_at(position: Vec3, target: Vec3) -> Self {
        let transform = Transform::from_translation(position).looking_at(target, Vec3::Y);
        Self {
            position,
            rotation: transform.rotation,
        }
    }
}

/// Исходные точки и индекс геометрии с материалами.
pub struct ScanScene {
    pub cloud: PointCloud,
    occlusion: Occlusion,
}

impl ScanScene {
    /// World-space geometry for the editor, already transformed and indexed.
    pub fn surfaces(&self) -> &[Surface] {
        &self.occlusion.triangles
    }
    pub fn pick(&self, origin: Vec3, direction: Dir3) -> Option<Vec3> {
        self.occlusion
            .trace(origin, *direction, f32::INFINITY, false)
            .map(|hit| origin + *direction * hit.distance)
    }
    pub fn new(cloud: PointCloud, triangles: Vec<[Vec3; 3]>) -> Self {
        Self::from_surfaces(
            cloud,
            triangles
                .into_iter()
                .map(|v| Surface::new(v, PointClass::Building))
                .collect(),
        )
    }
    pub fn from_surfaces(cloud: PointCloud, triangles: Vec<Surface>) -> Self {
        Self {
            cloud,
            occlusion: Occlusion::new(triangles),
        }
    }

    /// Применяет всю иерархию Transform и переводит Z-up генератора в Y-up.
    pub fn from_building(building: &Building) -> Self {
        fn collect(
            part: &Part,
            parent: Mat4,
            cloud: &mut PointCloud,
            triangles: &mut Vec<Surface>,
        ) {
            let world = parent
                * Mat4::from_scale_rotation_translation(
                    part.transform.scale,
                    part.transform.rotation,
                    part.transform.translation,
                );
            let mut local = part.cloud.clone();
            local.transform_by(world);
            cloud.merge(&local);
            for face in &part.faces {
                let vertices: Vec<_> = face
                    .triangulate()
                    .map(|p| world.transform_point3(p))
                    .collect();
                for triangle in vertices.chunks_exact(3) {
                    let mut t = Surface::new(
                        [triangle[0], triangle[1], triangle[2]],
                        PointClass::Building,
                    );
                    t.mirror = part.name.contains("стекло");
                    triangles.push(t);
                }
            }
            for child in &part.children {
                collect(child, world, cloud, triangles);
            }
        }
        let mut cloud = PointCloud::default();
        let mut triangles = Vec::new();
        collect(
            &building.root,
            Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2),
            &mut cloud,
            &mut triangles,
        );
        Self::from_surfaces(cloud, triangles)
    }

    /// Проверка видимости предшествует прореживанию: скрытая точка не занимает ячейку.
    pub fn scan(
        &self,
        pose: ScannerPose,
        config: &ScannerConfig,
        seed: Seed,
    ) -> Result<ScanFrame, &'static str> {
        self.measure(pose, config, seed, Sampling::default())
    }
    pub fn scan_spherical(
        &self,
        position: Vec3,
        config: &ScannerConfig,
        seed: Seed,
    ) -> Result<ScanFrame, &'static str> {
        self.measure(
            ScannerPose {
                position,
                rotation: Quat::IDENTITY,
            },
            config,
            seed,
            Sampling {
                sphere: true,
                ..Default::default()
            },
        )
    }

    pub fn measure(
        &self,
        pose: ScannerPose,
        config: &ScannerConfig,
        seed: Seed,
        sampling: Sampling,
    ) -> Result<ScanFrame, &'static str> {
        sampling.validate()?;
        if sampling.sphere {
            ScannerConfig {
                horizontal_fov: 1.,
                vertical_fov: 1.,
                ..config.clone()
            }
            .validate()?;
        } else {
            config.validate()?;
        }
        if !pose.position.is_finite()
            || !pose.rotation.is_finite()
            || !pose.rotation.is_normalized()
        {
            return Err("некорректная поза сканера");
        }
        if sampling.rays {
            return self.emit(pose, config, seed, sampling);
        }
        let mut gaps = seed.with_label("canopy").rng();
        let mut cells = HashMap::<(i64, i64), (usize, f32)>::new();
        let inverse_rotation = pose.rotation.inverse();
        let tan_h = (config.horizontal_fov * 0.5).tan();
        let tan_v = (config.vertical_fov * 0.5).tan();
        for (index, point) in self.cloud.points.iter().enumerate() {
            let delta = point.position - pose.position;
            let distance = delta.length();
            if !distance.is_finite()
                || distance < config.min_range
                || distance > config.max_range
                || distance <= f32::EPSILON
            {
                continue;
            }
            let local = inverse_rotation * delta;
            let depth = -local.z;
            let key = if sampling.sphere {
                let angle = angles(local).as_dvec2();
                let columns = (std::f64::consts::TAU * 10. / f64::from(config.sample_step)).ceil();
                let rows = (std::f64::consts::PI * 10. / f64::from(config.sample_step)).ceil();
                let col = (angle.x / std::f64::consts::TAU * columns)
                    .round()
                    .rem_euclid(columns);
                let row = ((angle.y / std::f64::consts::PI + 0.5) * rows)
                    .floor()
                    .clamp(0., rows - 1.);
                (col as i64, row as i64)
            } else {
                if depth <= 0.0 || local.x.abs() > depth * tan_h || local.y.abs() > depth * tan_v {
                    continue;
                }
                let cell =
                    (Vec2::new(local.x, local.y) * (10.0 / depth) / config.sample_step).floor();
                (cell.x as i64, cell.y as i64)
            };
            if cells
                .get(&key)
                .is_some_and(|&(_, nearest)| nearest <= distance)
            {
                continue;
            }
            if self
                .occlusion
                .trace(
                    pose.position,
                    delta / distance,
                    distance - config.surface_tolerance,
                    gaps.random::<f32>() < sampling.transmission,
                )
                .is_some()
            {
                continue;
            }
            cells.insert(key, (index, distance));
        }
        let mut source_indices: Vec<_> = cells.values().map(|(index, _)| *index).collect();
        source_indices.sort_unstable();
        let mut cloud = PointCloud::default();
        cloud
            .points
            .extend(source_indices.iter().map(|&i| self.cloud.points[i]));
        self.noise(&mut cloud, pose, config, seed, sampling);
        Ok(ScanFrame {
            source_indices,
            cloud,
        })
    }

    /// Scan an explicit sequence of poses (a trajectory) and accumulate the
    /// result. Each frame gets a deterministic child seed derived from `seed`
    /// and its index; repeated source hits are deduplicated by
    /// [`ScanAccumulator`], while low-noise returns are kept per frame.
    pub fn scan_trajectory(
        &self,
        poses: &[ScannerPose],
        config: &ScannerConfig,
        seed: Seed,
    ) -> Result<ScanAccumulator, &'static str> {
        config.validate()?;
        let mut accumulated = ScanAccumulator::new(self.cloud.points.len());
        for (index, &pose) in poses.iter().enumerate() {
            let frame = self.scan(
                pose,
                config,
                seed.with_label("trajectory-frame").child(index as u64),
            )?;
            accumulated.add(&frame);
        }
        Ok(accumulated)
    }
}

/// Сначала в cloud идут отсчёты, затем шум. В лучевом режиме индексов нет.
#[derive(Clone, Debug)]
pub struct ScanFrame {
    pub source_indices: Vec<usize>,
    pub cloud: PointCloud,
}

/// Накопитель одной сцены: повторные наблюдения исходных точек не дублируются.
pub struct ScanAccumulator {
    pub seen: Vec<bool>,
    pub cloud: PointCloud,
    pub frames: usize,
}

impl ScanAccumulator {
    pub fn new(source_count: usize) -> Self {
        Self {
            seen: vec![false; source_count],
            cloud: PointCloud::default(),
            frames: 0,
        }
    }

    pub fn add(&mut self, frame: &ScanFrame) {
        for (&index, &point) in frame.source_indices.iter().zip(&frame.cloud.points) {
            if !self.seen[index] {
                self.seen[index] = true;
                self.cloud.points.push(point);
            }
        }
        self.cloud
            .points
            .extend_from_slice(&frame.cloud.points[frame.source_indices.len()..]);
        self.frames += 1;
    }
}

/// Замкнутая круговая траектория: последнее положение не повторяет первое.
pub fn orbit_trajectory(target: Vec3, radius: f32, height: f32, frames: usize) -> Vec<ScannerPose> {
    (0..frames)
        .map(|i| {
            let angle = std::f32::consts::TAU * i as f32 / frames as f32;
            ScannerPose::looking_at(
                Vec3::new(
                    target.x + radius * angle.sin(),
                    height,
                    target.z + radius * angle.cos(),
                ),
                target,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
