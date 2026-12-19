//! Генерация зданий: чистые данные без привязки к рендерингу.
//!
//! Модуль пригоден и для headless-приложений (`MinimalPlugins`), и для
//! визуализации (см. [`crate::visual`]).

pub mod building;
pub mod config;
pub mod elements;
mod layout;
pub mod palette;
pub mod part;
pub mod preset;
pub mod roof;
mod roof_profiles;
mod special;

pub use building::{Building, BuildingColors};
pub use config::{BuildingConfig, BuildingPreset, RoofStyle};
pub use elements::Facade;
pub use layout::{BuildingElement, BuildingElementKind};
pub use part::Part;
