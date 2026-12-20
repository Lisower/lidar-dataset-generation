//! Data-driven terrain composition: reusable presets and collision-aware placement.
//!
//! [`TerrainScene`] exposes object poses, landscape/building landmarks and road
//! trajectories through the read-only query API in [`landmarks`].
pub mod debug;
pub mod landmarks;
pub mod placement;
pub mod preset;
pub mod scene;
pub mod sources;
mod streets;

pub use landmarks::{
    RoadPath, SceneObjectKind, SceneObjectPose, TerrainPointKind, TerrainPointOfInterest,
};
pub use placement::{PlacedObject, PlacementMap, PlacementRules};
pub use preset::{TerrainPreset, TerrainPresetData};
pub use scene::{
    GenerationStats, PlacedBuilding, RoadCorridor, TerrainScene, generate, generate_from_data,
    try_generate_from_data,
};
