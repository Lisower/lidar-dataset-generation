use super::*;
use std::f32::consts::{PI, TAU};

/// Sphere ignores the rectangular FOV. Transmission is a per-beam gap probability,
/// not a probability per triangle (which would depend on tessellation).
#[derive(Debug, Clone, Copy)]
pub struct Sampling {
    pub sphere: bool,
    pub rays: bool,
    pub transmission: f32,
    pub scatter: f32,
    pub reflection: f32,
    pub ray_budget: usize,
}
impl Default for Sampling {
    fn default() -> Self {
        Self {
            sphere: false,
            rays: false,
            transmission: 0.28,
            scatter: 0.,
            reflection: 0.,
            ray_budget: 1_000_000,
        }
    }
}
impl Sampling {
    pub fn realistic() -> Self {
        Self {
            scatter: 0.35,
            reflection: 0.4,
            ..default()
        }
    }
    pub fn validate(self) -> Result<(), &'static str> {
        if !(1..=8_000_000).contains(&self.ray_budget)
            || [self.transmission, self.scatter, self.reflection]
                .iter()
                .any(|p| !(0.0..=1.0).contains(p))
            || self.scatter + self.reflection > 1.0
        {
            return Err("Некорректные вероятности или бюджет лучей");
        }
        Ok(())
    }
}
pub(crate) fn angles(v: Vec3) -> Vec2 {
    Vec2::new(v.x.atan2(-v.z), v.y.atan2(v.x.hypot(v.z)))
}

impl ScanScene {
    /// Explicit poses, constant FOV and range. Density=None preserves sample_step.
    /// Each pose uses its own deterministic seed. Spherical shots can be combined too.
    pub fn measure_path(
        &self,
        poses: &[ScannerPose],
        config: &ScannerConfig,
        density: Option<f32>,
        sampling: Sampling,
        seed: Seed,
    ) -> Result<ScanAccumulator, &'static str> {
        config.validate()?;
        sampling.validate()?;
        let bounds = self.bounds().ok_or("Пустая сцена")?;
        if poses.is_empty() {
            return Err("Нужна хотя бы одна позиция");
        }
        let mut result = ScanAccumulator::new(self.cloud.len());
        for (index, &pose) in poses.iter().enumerate() {
            let c = bounds.for_frame(pose, config, density, poses.len());
            let frame = self.measure(pose, &c, seed.child(index as u64), sampling)?;
            result.add(&frame);
        }
        Ok(result)
    }

    /// Sample freestanding tripods. Reject roofs and water under the scanner.
    pub fn ground_stations(
        &self,
        count: usize,
        height: f32,
        seed: Seed,
    ) -> Result<Vec<ScannerPose>, &'static str> {
        let b = self.bounds().ok_or("Нет геометрии")?;
        if !(0.1..=30.).contains(&height) || count > 10000 {
            return Err("Некорректная высота или число станций");
        }
        let mut rng = seed.with_label("tripods").rng();
        let mut stations = Vec::with_capacity(count);
        for _ in 0..count {
            let mut found = false;
            for _ in 0..128 {
                let origin = Vec3::new(
                    rng.random_range(b.min.x..=b.max.x),
                    b.max.y + 1.,
                    rng.random_range(b.min.z..=b.max.z),
                );
                if let Some(hit) = self
                    .occlusion
                    .trace(origin, Vec3::NEG_Y, f32::INFINITY, true)
                    && hit.surface.class == PointClass::Ground
                {
                    let p = origin + Vec3::Y * (height - hit.distance);
                    stations.push(ScannerPose {
                        position: p,
                        rotation: Quat::from_rotation_y(rng.random_range(0.0..TAU)),
                    });
                    found = true;
                    break;
                }
            }
            if !found {
                return Err("Не найден открытый грунт для штатива");
            }
        }
        Ok(stations)
    }
    pub fn bounds(&self) -> Option<trajectory::SceneBounds> {
        self.occlusion
            .bounds()
            .or_else(|| trajectory::SceneBounds::from_cloud(&self.cloud))
    }
    pub(crate) fn emit(
        &self,
        pose: ScannerPose,
        c: &ScannerConfig,
        seed: Seed,
        s: Sampling,
    ) -> Result<ScanFrame, &'static str> {
        let (w, h) = if s.sphere {
            (TAU, PI)
        } else {
            (
                2. * (c.horizontal_fov * 0.5).tan(),
                2. * (c.vertical_fov * 0.5).tan(),
            )
        };
        let step = (c.sample_step / 10.).max((w * h / s.ray_budget as f32).sqrt());
        let rows = ((h / step).floor() as usize).clamp(1, s.ray_budget);
        let mut gaps = seed.with_label("canopy").rng();
        let mut cloud = PointCloud::default();
        for j in 0..rows {
            let y = ((j as f32 + 0.5) / rows as f32 - 0.5) * h;
            let (sy, cy) = y.sin_cos();
            let n = ((w / step * if s.sphere { cy } else { 1. }).floor() as usize)
                .clamp(1, s.ray_budget / rows);
            for i in 0..n {
                let x = ((i as f32 + 0.5) / n as f32 - 0.5) * w;
                let dir = pose.rotation
                    * if s.sphere {
                        Vec3::new(x.sin() * cy, sy, -x.cos() * cy)
                    } else {
                        Vec3::new(x, y, -1.).normalize()
                    };
                if let Some(hit) = self.occlusion.trace(
                    pose.position,
                    dir,
                    c.max_range,
                    gaps.random::<f32>() < s.transmission,
                ) && hit.distance >= c.min_range
                {
                    cloud.points.push(Point::new(
                        pose.position + dir * hit.distance,
                        hit.surface.class,
                    ));
                }
            }
        }
        self.noise(&mut cloud, pose, c, seed, s);
        Ok(ScanFrame {
            source_indices: Vec::new(),
            cloud,
        })
    }

    fn ghost(&self, origin: Vec3, dir: Vec3, d: f32, c: &ScannerConfig) -> Option<Vec3> {
        let hit = self.occlusion.trace(origin, dir, d + 0.05, false)?;
        if !hit.surface.mirror || (hit.distance - d).abs() > 0.05 {
            return None;
        }
        let [a, b, e] = hit.surface.vertices;
        let n = (b - a).cross(e - a).normalize();
        let bounce = dir - 2. * dir.dot(n) * n;
        let second = self.occlusion.trace(
            origin + dir * hit.distance + bounce * 0.001,
            bounce,
            c.max_range - hit.distance - 0.001,
            false,
        )?;
        Some(origin + dir * (hit.distance + 0.001 + second.distance))
    }
    pub(crate) fn noise(
        &self,
        cloud: &mut PointCloud,
        pose: ScannerPose,
        c: &ScannerConfig,
        seed: Seed,
        s: Sampling,
    ) {
        if c.noise_probability == 0. {
            return;
        }
        let mut rng = seed.with_label("returns").rng();
        for i in 0..cloud.len() {
            let p = cloud.points[i].position;
            if rng.random::<f32>() >= c.noise_probability {
                continue;
            }
            let d = p.distance(pose.position);
            let dir = (p - pose.position).normalize_or_zero();
            let kind = rng.random::<f32>();
            let noisy = if kind < s.scatter {
                pose.position + dir * rng.random_range(c.min_range..=d.max(c.min_range))
            } else if kind < s.scatter + s.reflection
                && let Some(g) = self.ghost(pose.position, dir, d, c)
            {
                g
            } else {
                // Triangular range error, bounded at the specified amplitude.
                p + dir * ((rng.random::<f32>() - rng.random::<f32>()) * c.noise_extent)
            };
            cloud.points.push(Point::new(noisy, PointClass::LowNoise));
        }
    }
}

/// Fixed FOV for an entire path, including the most oblique frame.
impl trajectory::SceneBounds {
    pub fn plan(
        self,
        poses: &[ScannerPose],
        base: &ScannerConfig,
        auto_fov: bool,
    ) -> ScannerConfig {
        let mut c = base.clone();
        if auto_fov && !poses.is_empty() {
            c.horizontal_fov = 0.;
            c.vertical_fov = 0.;
        }
        for &pose in poses {
            let fit = self.fit_config(pose, base);
            if auto_fov {
                c.horizontal_fov = c.horizontal_fov.max(fit.horizontal_fov);
                c.vertical_fov = c.vertical_fov.max(fit.vertical_fov);
            }
            c.max_range = c.max_range.max(fit.max_range);
        }
        c
    }
    /// Target density on a plane normal to the central beam at scene centre.
    pub fn for_frame(
        self,
        pose: ScannerPose,
        base: &ScannerConfig,
        density: Option<f32>,
        frames: usize,
    ) -> ScannerConfig {
        let mut c = base.clone();
        if let Some(d) = density {
            c.sample_step = 10. / (pose.position.distance(self.center()).max(0.1) * d.sqrt());
        }
        c.noise_probability /= frames.max(1) as f32;
        c
    }
}
