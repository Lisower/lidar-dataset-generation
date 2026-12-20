//! Important points and paths of a generated landscape.
//!
//! The data is extracted from the same [`TerrainFeature`] curves that built the
//! relief and from the generated [`Heightfield`]. Coordinates are in the
//! generators' Z-up world (XY map, Z elevation/water level).
//!
//! This is a read-only query API for scan planning and scene tools: it does not
//! change the landscape or its point clouds.

use bevy::math::{Vec2, Vec3};

use super::config::Longitudinal;
use super::features::TerrainFeature;
use super::landscape::Landscape;

/// Kind of an important point on a landscape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LandscapePointKind {
    /// Highest point along a ridge feature (a hill or dune crest).
    Hilltop,
    /// Global highest point of the generated heightfield.
    HighestPoint,
    /// Global lowest point of the generated heightfield.
    LowestPoint,
    /// Center of a closed pond/basin at its water level.
    PondCenter,
    /// Drop of a waterfall/cascade along a wet channel.
    Waterfall,
    /// Bottom point of a canyon/gorge channel.
    CanyonBottom,
}

/// An important point in landscape-local Z-up coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LandscapePoint {
    pub kind: LandscapePointKind,
    /// Position on the map, Z is terrain or water height.
    pub position: Vec3,
    /// Index of the terrain feature that produced the point, if any.
    pub feature: Option<usize>,
}

/// Kind of a landscape path/trajectory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LandscapePathKind {
    /// Wet river/stream/waterfall channel.
    River,
    /// Ridge/crest line of a raised step feature.
    Ridge,
    /// Shoreline: a pond contour or a waterline dip/drop feature.
    Shore,
    /// Canyon/gorge channel, wet or dry.
    Canyon,
    /// Other step/ledge line (terrace edge, slope transition).
    Ledge,
}

/// A polyline following an important landscape feature in Z-up coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct LandscapePath {
    pub kind: LandscapePathKind,
    /// Sampled points along the curve. For a closed path the last point is not
    /// repeated; the closing segment goes back to the first point.
    pub points: Vec<Vec3>,
    pub closed: bool,
    /// Representative full corridor width in metres; zero for centerlines.
    pub width: f32,
    /// Whether the path lies on water (river surface, shoreline, pond rim).
    pub water: bool,
    /// Index of the terrain feature that produced the path, if any.
    pub feature: Option<usize>,
}

impl LandscapePath {
    /// Number of segments (closed paths include the closing segment).
    fn segments(&self) -> usize {
        let n = self.points.len();
        if n < 2 {
            0
        } else if self.closed {
            n
        } else {
            n - 1
        }
    }

    fn segment(&self, index: usize) -> (Vec3, Vec3) {
        let n = self.points.len();
        (self.points[index % n], self.points[(index + 1) % n])
    }

    /// Length of the polyline in 3D, metres.
    pub fn length(&self) -> f32 {
        (0..self.segments())
            .map(|i| {
                let (a, b) = self.segment(i);
                a.distance(b)
            })
            .sum()
    }

    /// Point on the path by normalized 3D arc length `t ∈ [0, 1]`.
    pub fn point_at(&self, t: f32) -> Vec3 {
        if self.points.is_empty() {
            return Vec3::ZERO;
        }
        let segments = self.segments();
        if segments == 0 {
            return self.points[0];
        }
        let length = self.length();
        if !length.is_finite() || length <= 1e-6 {
            return self.points[0];
        }
        let target = t.clamp(0.0, 1.0) * length;
        let mut arc = 0.0;
        for i in 0..segments {
            let (a, b) = self.segment(i);
            let len = a.distance(b);
            if arc + len >= target - 1e-5 {
                let f = if len > 1e-6 {
                    ((target - arc) / len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return a.lerp(b, f);
            }
            arc += len;
        }
        *self.points.last().unwrap_or(&Vec3::ZERO)
    }

    /// Unit tangent of the segment containing normalized arc-length `t`.
    pub fn tangent_at(&self, t: f32) -> Vec3 {
        let segments = self.segments();
        if segments == 0 {
            return Vec3::Z;
        }
        let length = self.length();
        if !length.is_finite() || length <= 1e-6 {
            return Vec3::Z;
        }
        let target = t.clamp(0.0, 1.0) * length;
        let mut arc = 0.0;
        for i in 0..segments {
            let (a, b) = self.segment(i);
            let len = a.distance(b);
            if arc + len >= target - 1e-5 || i == segments - 1 {
                let dir = b - a;
                return dir.try_normalize().unwrap_or(Vec3::Z);
            }
            arc += len;
        }
        Vec3::Z
    }

    /// Sample `count` evenly spaced points along the path (`count >= 2`).
    pub fn sampled(&self, count: usize) -> Vec<Vec3> {
        let count = count.max(2);
        (0..count)
            .map(|i| self.point_at(i as f32 / (count - 1) as f32))
            .collect()
    }
}

impl Landscape {
    /// Water surface level that applies at `p`, if the preset defines one.
    ///
    /// This is a level query (used for sampling shorelines), not a wet/dry test:
    /// compare the terrain height to it, or use [`Self::surface_at`].
    pub fn water_level_at(&self, p: Vec2) -> Option<f32> {
        for feature in &self.config.features {
            if let Some(water) = feature.water_at(p) {
                return Some(water);
            }
        }
        if self.has_water {
            self.config.water_level
        } else {
            None
        }
    }

    /// Terrain or water surface point at `p` in Z-up coordinates.
    pub fn surface_at(&self, p: Vec2) -> Vec3 {
        let ground = self.heightfield.height_at(p.x, p.y);
        let z = self
            .water_level_at(p)
            .filter(|&water| water > ground)
            .unwrap_or(ground);
        Vec3::new(p.x, p.y, z)
    }

    /// Important points of this landscape in deterministic feature order.
    pub fn points_of_interest(&self) -> Vec<LandscapePoint> {
        let mut points = Vec::new();
        for (feature_index, feature) in self.config.features.iter().enumerate() {
            match feature {
                TerrainFeature::Channel(channel) => {
                    if channel.wet
                        && let Longitudinal::Nodes(nodes) = &channel.water
                    {
                        for pair in nodes.windows(2) {
                            let drop = pair[0].y - pair[1].y;
                            if drop > 0.8 && pair[1].x - pair[0].x <= 0.05 {
                                let t = ((pair[0].x + pair[1].x) * 0.5).clamp(0.0, 1.0);
                                let xy = channel.curve.point_at(t);
                                let z = channel.water.water(t);
                                points.push(LandscapePoint {
                                    kind: LandscapePointKind::Waterfall,
                                    position: Vec3::new(xy.x, xy.y, z),
                                    feature: Some(feature_index),
                                });
                            }
                        }
                    }
                    if channel_is_canyon(channel) {
                        let t = 0.5;
                        let xy = channel.curve.point_at(t);
                        let z = self.heightfield.height_at(xy.x, xy.y);
                        points.push(LandscapePoint {
                            kind: LandscapePointKind::CanyonBottom,
                            position: Vec3::new(xy.x, xy.y, z),
                            feature: Some(feature_index),
                        });
                    }
                }
                TerrainFeature::Bowl(bowl) => {
                    let mut sum = Vec2::ZERO;
                    for &p in &bowl.contour.points {
                        sum += p;
                    }
                    let count = bowl.contour.points.len().max(1) as f32;
                    let center = sum / count;
                    points.push(LandscapePoint {
                        kind: LandscapePointKind::PondCenter,
                        position: Vec3::new(center.x, center.y, bowl.water_level),
                        feature: Some(feature_index),
                    });
                }
                TerrainFeature::Step(step) => {
                    if step_is_ridge(step) {
                        let mut best: Option<(f32, Vec3)> = None;
                        for p in &step.curve.points {
                            let z = self.heightfield.height_at(p.x, p.y);
                            if best.is_none_or(|(height, _)| z > height) {
                                best = Some((z, Vec3::new(p.x, p.y, z)));
                            }
                        }
                        if let Some((_, position)) = best {
                            points.push(LandscapePoint {
                                kind: LandscapePointKind::Hilltop,
                                position,
                                feature: Some(feature_index),
                            });
                        }
                    }
                }
            }
        }

        if let Some(position) = self.extreme_point(true) {
            points.push(LandscapePoint {
                kind: LandscapePointKind::HighestPoint,
                position,
                feature: None,
            });
        }
        if let Some(position) = self.extreme_point(false) {
            points.push(LandscapePoint {
                kind: LandscapePointKind::LowestPoint,
                position,
                feature: None,
            });
        }
        points
    }

    /// Important paths and trajectories of this landscape.
    pub fn paths(&self) -> Vec<LandscapePath> {
        let mut paths = Vec::new();
        for (feature_index, feature) in self.config.features.iter().enumerate() {
            match feature {
                TerrainFeature::Channel(channel) => {
                    let canyon = channel_is_canyon(channel);
                    let points: Vec<Vec3> = channel
                        .curve
                        .points
                        .iter()
                        .enumerate()
                        .map(|(index, p)| {
                            let t = path_parameter(&channel.curve, index);
                            let z = if channel.wet {
                                channel.water.water(t)
                            } else {
                                self.heightfield.height_at(p.x, p.y)
                            };
                            Vec3::new(p.x, p.y, z)
                        })
                        .collect();
                    paths.push(LandscapePath {
                        kind: if canyon {
                            LandscapePathKind::Canyon
                        } else {
                            LandscapePathKind::River
                        },
                        points,
                        closed: false,
                        width: channel.width_at(0.5) * 2.0,
                        water: channel.wet,
                        feature: Some(feature_index),
                    });
                }
                TerrainFeature::Bowl(bowl) => {
                    let points: Vec<Vec3> = bowl
                        .contour
                        .points
                        .iter()
                        .map(|p| Vec3::new(p.x, p.y, bowl.water_level))
                        .collect();
                    paths.push(LandscapePath {
                        kind: LandscapePathKind::Shore,
                        points,
                        closed: true,
                        width: 0.0,
                        water: true,
                        feature: Some(feature_index),
                    });
                }
                TerrainFeature::Step(step) => {
                    let ridge = step_is_ridge(step);
                    let shore = !ridge
                        && self.config.water_level.is_some_and(|w| {
                            step_is_dip(step)
                                || (self.config.base.z0 + step.profile.eval(0.0) - w).abs() < 0.01
                        });
                    let water = if shore { self.config.water_level } else { None };
                    let points: Vec<Vec3> = step
                        .curve
                        .points
                        .iter()
                        .map(|p| {
                            let z = water.unwrap_or_else(|| self.heightfield.height_at(p.x, p.y));
                            Vec3::new(p.x, p.y, z)
                        })
                        .collect();
                    paths.push(LandscapePath {
                        kind: if ridge {
                            LandscapePathKind::Ridge
                        } else if shore {
                            LandscapePathKind::Shore
                        } else {
                            LandscapePathKind::Ledge
                        },
                        points,
                        closed: step.curve.closed,
                        width: 0.0,
                        water: shore,
                        feature: Some(feature_index),
                    });
                }
            }
        }
        paths
    }

    fn extreme_point(&self, highest: bool) -> Option<Vec3> {
        let hf = &self.heightfield;
        let mut best: Option<(f32, Vec3)> = None;
        for (i, j, xy) in hf.nodes() {
            let z = hf.values[j * hf.n + i];
            if !z.is_finite() {
                continue;
            }
            let better = match best {
                None => true,
                Some((current, _)) => {
                    if highest {
                        z > current
                    } else {
                        z < current
                    }
                }
            };
            if better {
                best = Some((z, Vec3::new(xy.x, xy.y, z)));
            }
        }
        best.map(|(_, position)| position)
    }
}

/// Parameter along an open curve for vertex `index`, based on horizontal arc
/// length (Z is sampled separately from terrain/water).
fn path_parameter(curve: &super::curve::Curve, index: usize) -> f32 {
    if curve.points.len() < 2 {
        return 0.0;
    }
    let index = index.min(curve.points.len() - 1);
    let mut before = 0.0;
    for pair in curve.points[..index].windows(2) {
        before += pair[0].distance(pair[1]);
    }
    let mut total = 0.0;
    for pair in curve.points.windows(2) {
        total += pair[0].distance(pair[1]);
    }
    if total <= 1e-6 {
        0.0
    } else {
        (before / total).clamp(0.0, 1.0)
    }
}

fn channel_is_canyon(channel: &super::features::ChannelFeature) -> bool {
    !channel.wet || channel.depth >= 4.5
}

fn step_is_ridge(step: &super::features::StepFeature) -> bool {
    let center = step.profile.eval(0.0);
    center > step.profile.eval(-12.0) + 0.05 && center > step.profile.eval(12.0) + 0.05
}

fn step_is_dip(step: &super::features::StepFeature) -> bool {
    let center = step.profile.eval(0.0);
    center + 0.15 < step.profile.eval(-12.0) && center + 0.15 < step.profile.eval(12.0)
}

#[cfg(test)]
mod tests {
    use generation_core::Seed;

    use super::*;
    use crate::generation::landscape::generate;
    use crate::generation::preset::{LandscapePreset, resolve};

    #[test]
    fn every_preset_exposes_finite_points_and_paths() {
        for preset in LandscapePreset::ALL {
            for seed in 0..4u64 {
                let config = resolve(preset, Seed::new(seed));
                let land = generate(&config);
                let points = land.points_of_interest();
                assert!(
                    !points.is_empty(),
                    "{preset:?} seed={seed}: нет важных точек"
                );
                for point in &points {
                    assert!(
                        point.position.is_finite(),
                        "{preset:?} seed={seed}: {point:?}"
                    );
                }
                for path in land.paths() {
                    assert!(!path.points.is_empty(), "{preset:?} seed={seed}");
                    assert!(path.points.iter().all(|p| p.is_finite()));
                    assert!(path.point_at(0.5).is_finite());
                    assert!(path.tangent_at(0.5).is_finite());
                    let sampled = path.sampled(5);
                    assert_eq!(sampled.len(), 5);
                    assert_eq!(sampled[0], path.point_at(0.0));
                }
                assert!(land.surface_at(Vec2::ZERO).is_finite());
            }
        }
    }

    #[test]
    fn river_has_wet_path_and_width() {
        let config = resolve(LandscapePreset::River, Seed::new(5));
        let land = generate(&config);
        let river = land
            .paths()
            .into_iter()
            .find(|path| path.kind == LandscapePathKind::River)
            .expect("речка должна дать путь русла");
        assert!(!river.closed);
        assert!(river.water);
        assert!(river.width > 5.0);
        assert!(river.points.len() >= 2);
        for p in &river.points {
            let xy = p.truncate();
            let expected = land
                .water_level_at(xy)
                .expect("вода русла должна быть определена");
            assert!((p.z - expected).abs() < 1e-4);
        }
        assert!(river.point_at(0.25).is_finite());
        assert!(river.tangent_at(0.25).is_finite());
        assert_eq!(river.sampled(4).len(), 4);
    }

    #[test]
    fn pond_has_center_and_closed_shore() {
        let config = resolve(LandscapePreset::Pond, Seed::new(7));
        let land = generate(&config);
        let shore = land
            .paths()
            .into_iter()
            .find(|path| path.kind == LandscapePathKind::Shore && path.closed)
            .expect("пруд должен дать замкнутый берег");
        assert!(shore.water);
        assert!(shore.points.len() > 8);
        let center = land
            .points_of_interest()
            .into_iter()
            .find(|point| point.kind == LandscapePointKind::PondCenter)
            .expect("центр пруда");
        assert!(center.position.is_finite());
        assert_eq!(center.feature, Some(0));
        // Центр чаши находится внутри замкнутого контура берега.
        let inside = {
            let mut inside = false;
            let n = shore.points.len();
            let p = center.position.truncate();
            for i in 0..n {
                let a = shore.points[i].truncate();
                let b = shore.points[(i + 1) % n].truncate();
                let dy = b.y - a.y;
                if dy.abs() > 1e-9 && (a.y > p.y) != (b.y > p.y) {
                    let x = a.x + (p.y - a.y) * (b.x - a.x) / dy;
                    if x > p.x {
                        inside = !inside;
                    }
                }
            }
            inside
        };
        assert!(inside, "центр пруда должен быть внутри контура");
    }

    #[test]
    fn hills_expose_ridges_and_hilltops() {
        let config = resolve(LandscapePreset::Hills, Seed::new(11));
        let land = generate(&config);
        let ridge_count = land
            .paths()
            .iter()
            .filter(|path| path.kind == LandscapePathKind::Ridge)
            .count();
        let hilltops = land
            .points_of_interest()
            .iter()
            .filter(|point| point.kind == LandscapePointKind::Hilltop)
            .count();
        assert_eq!(
            ridge_count,
            config.features.len(),
            "каждый холм должен дать гряду"
        );
        assert_eq!(hilltops, ridge_count);
    }

    #[test]
    fn waterfalls_expose_cascade_points() {
        let config = resolve(LandscapePreset::Waterfalls, Seed::new(42));
        let land = generate(&config);
        let falls: Vec<_> = land
            .points_of_interest()
            .into_iter()
            .filter(|point| point.kind == LandscapePointKind::Waterfall)
            .collect();
        assert!(!falls.is_empty(), "водопад должен дать точки каскадов");
        assert!(falls.iter().all(|p| p.position.is_finite()));
    }

    #[test]
    fn dry_gorge_path_is_canyon_not_river() {
        let config = resolve(LandscapePreset::Gorge, Seed::new(0));
        let dry = match &config.features[0] {
            TerrainFeature::Channel(channel) => !channel.wet,
            _ => false,
        };
        if dry {
            let land = generate(&config);
            let path = &land.paths()[0];
            assert_eq!(path.kind, LandscapePathKind::Canyon);
            assert!(!path.water);
            assert!(
                land.points_of_interest()
                    .iter()
                    .any(|p| p.kind == LandscapePointKind::CanyonBottom)
            );
        }
    }
}
