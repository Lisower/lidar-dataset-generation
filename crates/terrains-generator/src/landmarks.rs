//! Query API for important points, object poses and trajectories of a
//! generated [`TerrainScene`](crate::TerrainScene).
//!
//! Coordinates are in the generators' Z-up world: XY is the horizontal map
//! and Z is terrain/water elevation. Use these read-only queries to plan LiDAR
//! scans, drive a director camera or inspect placements.

use bevy::math::{Quat, Vec3};
use buildings_generator::{BuildingElementKind, Facade};
use landscapes_generator::{LandscapePath, LandscapePointKind};

use crate::scene::{PlacedBuilding, TerrainScene};

/// Kind of a placed scene object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SceneObjectKind {
    Tree,
    Bush,
    Grass,
    Building,
}

/// World pose of a placed scene object (Z-up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneObjectPose {
    pub kind: SceneObjectKind,
    /// Index inside the corresponding list of [`TerrainScene`].
    pub index: usize,
    /// Base/world position; Z is terrain height (or the grass instance's height).
    pub position: Vec3,
    /// Rotation around the world Z axis, radians (counter-clockwise looking down).
    pub rotation: f32,
    /// Uniform scale (1 for generated trees, bushes and buildings).
    pub scale: f32,
}

impl SceneObjectPose {
    /// Local +X axis rotated by this pose's yaw.
    pub fn forward(self) -> Vec3 {
        Quat::from_rotation_z(self.rotation) * Vec3::X
    }

    /// Local +Y axis rotated by this pose's yaw.
    pub fn side(self) -> Vec3 {
        Quat::from_rotation_z(self.rotation) * Vec3::Y
    }

    /// Local up axis (always world +Z).
    pub fn up(self) -> Vec3 {
        Vec3::Z
    }
}

/// Kind of an important terrain point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerrainPointKind {
    /// Point extracted from the landscape ([`LandscapePointKind`]).
    Landscape(LandscapePointKind),
    /// Front entrance of a placed building in world coordinates.
    BuildingEntrance,
}

/// Important point in terrain world coordinates (Z-up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainPointOfInterest {
    pub kind: TerrainPointKind,
    pub position: Vec3,
    /// Feature index for landscape points or building index for entrances.
    pub index: Option<usize>,
}

/// A road centerline in terrain world coordinates (Z-up).
#[derive(Debug, Clone, PartialEq)]
pub struct RoadPath {
    /// Index in [`TerrainScene::roads`].
    pub road_index: usize,
    /// Sampled centerline points following terrain height.
    pub points: Vec<Vec3>,
    /// Corridor width in metres.
    pub width: f32,
}

impl RoadPath {
    fn segment(&self, index: usize) -> (Vec3, Vec3) {
        (self.points[index], self.points[index + 1])
    }

    /// Length of the polyline in 3D, metres.
    pub fn length(&self) -> f32 {
        self.points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum()
    }

    /// Point on the road centerline by normalized 3D arc length `t ∈ [0, 1]`.
    pub fn point_at(&self, t: f32) -> Vec3 {
        if self.points.is_empty() {
            return Vec3::ZERO;
        }
        if self.points.len() == 1 {
            return self.points[0];
        }
        let length = self.length();
        if !length.is_finite() || length <= 1e-6 {
            return self.points[0];
        }
        let target = t.clamp(0.0, 1.0) * length;
        let mut arc = 0.0;
        for i in 0..self.points.len() - 1 {
            let (a, b) = self.segment(i);
            let len = a.distance(b);
            if arc + len >= target - 1e-5 || i + 2 == self.points.len() {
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
        if self.points.len() < 2 {
            return Vec3::X;
        }
        let length = self.length();
        if !length.is_finite() || length <= 1e-6 {
            return Vec3::X;
        }
        let target = t.clamp(0.0, 1.0) * length;
        let mut arc = 0.0;
        for i in 0..self.points.len() - 1 {
            let (a, b) = self.segment(i);
            let len = a.distance(b);
            if arc + len >= target - 1e-5 || i + 2 == self.points.len() {
                return (b - a).try_normalize().unwrap_or(Vec3::X);
            }
            arc += len;
        }
        Vec3::X
    }

    /// Sample `count` evenly spaced points along the road (`count >= 2`).
    pub fn sampled(&self, count: usize) -> Vec<Vec3> {
        let count = count.max(2);
        (0..count)
            .map(|i| self.point_at(i as f32 / (count - 1) as f32))
            .collect()
    }
}

impl PlacedBuilding {
    /// Transform a building-local Z-up point into terrain world coordinates.
    pub fn local_to_world(&self, local: Vec3) -> Vec3 {
        self.position + Quat::from_rotation_z(self.rotation) * local
    }

    /// World position of the main front entrance.
    pub fn entrance_position(&self) -> Vec3 {
        self.local_to_world(self.building.front_position())
    }

    /// Facade side treated as the building front.
    pub fn front_facade(&self) -> Facade {
        self.building.front_facade()
    }

    /// World positions of all windows on this building.
    pub fn window_positions(&self) -> Vec<Vec3> {
        self.building
            .windows()
            .map(|element| self.local_to_world(element.position()))
            .collect()
    }

    /// Kinds and world positions of all building elements (windows, doors,
    /// balconies, roof parts, etc.).
    pub fn element_positions(&self) -> Vec<(BuildingElementKind, Vec3)> {
        self.building
            .elements()
            .map(|element| (element.kind, self.local_to_world(element.position())))
            .collect()
    }
}

impl TerrainScene {
    /// Poses of every placed tree, bush, grass tuft and building.
    pub fn object_poses(&self) -> Vec<SceneObjectPose> {
        let mut poses = Vec::with_capacity(self.object_count());
        for (index, placed) in self.trees.iter().enumerate() {
            let z = self
                .landscape
                .heightfield
                .height_at(placed.position.x, placed.position.y);
            poses.push(SceneObjectPose {
                kind: SceneObjectKind::Tree,
                index,
                position: placed.position.extend(z),
                rotation: placed.rotation,
                scale: 1.0,
            });
        }
        for (index, placed) in self.bushes.iter().enumerate() {
            let z = self
                .landscape
                .heightfield
                .height_at(placed.position.x, placed.position.y);
            poses.push(SceneObjectPose {
                kind: SceneObjectKind::Bush,
                index,
                position: placed.position.extend(z),
                rotation: placed.rotation,
                scale: 1.0,
            });
        }
        for (index, instance) in self.grass.instances.iter().enumerate() {
            poses.push(SceneObjectPose {
                kind: SceneObjectKind::Grass,
                index,
                position: instance.position,
                rotation: instance.rotation,
                scale: instance.scale,
            });
        }
        for (index, placed) in self.buildings.iter().enumerate() {
            poses.push(SceneObjectPose {
                kind: SceneObjectKind::Building,
                index,
                position: placed.position,
                rotation: placed.rotation,
                scale: 1.0,
            });
        }
        poses
    }

    /// Important landscape points plus placed-building entrances.
    pub fn points_of_interest(&self) -> Vec<TerrainPointOfInterest> {
        let mut points: Vec<TerrainPointOfInterest> = self
            .landscape
            .points_of_interest()
            .into_iter()
            .map(|point| TerrainPointOfInterest {
                kind: TerrainPointKind::Landscape(point.kind),
                position: point.position,
                index: point.feature,
            })
            .collect();
        for (index, placed) in self.buildings.iter().enumerate() {
            points.push(TerrainPointOfInterest {
                kind: TerrainPointKind::BuildingEntrance,
                position: placed.entrance_position(),
                index: Some(index),
            });
        }
        points
    }

    /// Paths of landscape features (river, ridge, shore, canyon, ledges).
    pub fn landscape_paths(&self) -> Vec<LandscapePath> {
        self.landscape.paths()
    }

    /// Road centerline trajectories at terrain height.
    pub fn road_paths(&self) -> Vec<RoadPath> {
        self.roads
            .iter()
            .enumerate()
            .map(|(road_index, road)| {
                let delta = road.end - road.start;
                let steps = ((delta.length() / 2.0).ceil() as usize).max(1);
                let points = (0..=steps)
                    .map(|step| {
                        let t = step as f32 / steps as f32;
                        let xy = road.start + delta * t;
                        self.landscape.surface_at(xy)
                    })
                    .collect();
                RoadPath {
                    road_index,
                    points,
                    width: road.width,
                }
            })
            .collect()
    }
}
