//! Воспроизводимые маршруты и автоматическое наведение по границам сцены.
use crate::{ScannerConfig, ScannerPose, orbit_trajectory};
use bevy::prelude::*;
use generation_core::{PointCloud, Seed};
use rand::RngExt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrajectoryKind {
    #[default]
    Orbit,
    Line,
    Polyline,
    Bezier,
    Stations,
}

#[derive(Clone, Copy, Debug)]
pub struct SceneBounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl SceneBounds {
    pub fn from_cloud(cloud: &PointCloud) -> Option<Self> {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for p in cloud.positions().filter(|p| p.is_finite()) {
            min = min.min(p);
            max = max.max(p);
        }
        min.is_finite().then_some(Self { min, max })
    }

    pub fn center(self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
    pub fn radius(self) -> f32 {
        ((self.max - self.min).length() * 0.5).max(1.0)
    }

    /// Высоты воздушных маршрутов считаются от верхней границы геометрии.
    pub fn trajectory(self, kind: TrajectoryKind, frames: usize, seed: Seed) -> Vec<ScannerPose> {
        let mut rng = seed.with_label("scanner-trajectory").rng();
        let center = self.center();
        let radius = self.radius();
        match kind {
            TrajectoryKind::Orbit => {
                let height =
                    rng.random_range(self.max.y + 0.25 * radius..self.max.y + 1.5 * radius);
                let phase = rng.random_range(0.0..std::f32::consts::TAU);
                let rotation = Quat::from_rotation_y(phase);
                orbit_trajectory(center, radius * rng.random_range(1.3..2.5), height, frames)
                    .into_iter()
                    .map(|pose| {
                        ScannerPose::looking_at(
                            center + rotation * (pose.position - center),
                            center,
                        )
                    })
                    .collect()
            }
            _ => {
                let angle = rng.random_range(0.0..std::f32::consts::TAU);
                let dir = Vec3::new(angle.cos(), 0., angle.sin());
                let side = dir.cross(Vec3::Y);
                let midpoint = Vec3::new(
                    center.x,
                    self.max.y + radius * rng.random_range(0.85..1.45),
                    center.z,
                );
                let n = match kind {
                    TrajectoryKind::Line => 2,
                    TrajectoryKind::Stations => frames,
                    _ => 4,
                };
                let controls: Vec<_> = (0..n)
                    .map(|i| {
                        let x = if kind == TrajectoryKind::Stations {
                            rng.random_range(-0.8..0.8)
                        } else {
                            2. * i as f32 / (n - 1) as f32 - 1.
                        };
                        let p = midpoint
                            + radius
                                * (dir * x
                                    + side * rng.random_range(-0.65..0.65)
                                    + Vec3::Y * rng.random_range(0.0..0.35));
                        ScannerPose::looking_at(p, center)
                    })
                    .collect();
                if kind == TrajectoryKind::Stations {
                    return controls;
                }
                interpolate(&controls, frames, kind == TrajectoryKind::Bezier)
                    .into_iter()
                    .map(|p| ScannerPose::looking_at(p.position, center))
                    .collect()
            }
        }
    }

    /// Reproducible targeting offset, independent of route randomization.
    pub fn randomized(self, kind: TrajectoryKind, frames: usize, seed: Seed) -> Vec<ScannerPose> {
        let mut rng = seed.with_label("aim").rng();
        let offset = Vec3::new(
            rng.random_range(-0.16..0.16),
            rng.random_range(-0.12..0.12),
            rng.random_range(-0.16..0.16),
        ) * (self.max - self.min);
        self.trajectory(kind, frames, seed)
            .into_iter()
            .map(|p| ScannerPose::looking_at(p.position, self.center() + offset))
            .collect()
    }
    /// Поле зрения охватывает угловые проекции всех восьми углов AABB.
    /// Дальность увеличивается до границ сцены; шаг и шум сохраняются.
    pub fn fit_config(self, pose: ScannerPose, base: &ScannerConfig) -> ScannerConfig {
        let mut horizontal = 0.0_f32;
        let mut vertical = 0.0_f32;
        for x in [self.min.x, self.max.x] {
            for y in [self.min.y, self.max.y] {
                for z in [self.min.z, self.max.z] {
                    let p = pose.rotation.inverse() * (Vec3::new(x, y, z) - pose.position);
                    horizontal = horizontal.max(p.x.abs().atan2(-p.z));
                    vertical = vertical.max(p.y.abs().atan2(-p.z));
                }
            }
        }
        let mut config = base.clone();
        config.max_range = config
            .max_range
            .max(pose.position.distance(self.center()) + self.radius() + 1.0);
        config.horizontal_fov = (horizontal * 2.0 + 5.0_f32.to_radians())
            .clamp(10.0_f32.to_radians(), 175.0_f32.to_radians());
        config.vertical_fov = (vertical * 2.0 + 5.0_f32.to_radians())
            .clamp(10.0_f32.to_radians(), 175.0_f32.to_radians());
        config
    }
}

/// Piecewise linear or de Casteljau interpolation, including orientations.
/// Up to four controls per Bézier segment. Endpoints are shared.
pub fn interpolate(keys: &[ScannerPose], frames: usize, bezier: bool) -> Vec<ScannerPose> {
    if keys.is_empty() {
        return vec![];
    }
    let stride = if bezier { 3 } else { 1 };
    let segments = (keys.len() - 1).div_ceil(stride).max(1);
    (0..frames)
        .map(|i| {
            let u = if frames == 1 {
                0.5
            } else {
                i as f32 / (frames - 1) as f32
            } * segments as f32;
            let segment = (u as usize).min(segments - 1);
            let t = u - segment as f32;
            let start = segment * stride;
            let n = (keys.len() - start).min(stride + 1);
            let mut a = [keys[start]; 4];
            a[..n].copy_from_slice(&keys[start..start + n]);
            for k in (1..n).rev() {
                for j in 0..k {
                    a[j] = ScannerPose {
                        position: a[j].position.lerp(a[j + 1].position, t),
                        rotation: a[j].rotation.slerp(a[j + 1].rotation, t),
                    };
                }
            }
            a[0]
        })
        .collect()
}
