//! Генерация ландшафта: чистые данные без привязки к рендерингу.
//!
//! Ландшафт 100×100 м: грунт (рельеф) + вода + облака точек. Генерация
//! полностью детерминирована от seed и построена вокруг «линий деформации»
//! рельефа (идея, описанная в тред-запросе и ответах экспертов):
//!
//! 1. **Базовая плоскость** ([`BasePlane`]) задаёт общий наклон территории —
//!    от плоской равнины до склона.
//! 2. **Линии-деформации** ([`TerrainFeature`]): кривая хранит не высоту,
//!    а поперечный профиль относительно себя; высота в точке считается по
//!    (знаковому) расстоянию до кривой ([`Profile`]) или путём врезания
//!    минимумом по абсолютному дну (русло/каньон/чаша).
//! 3. **fBm-шум** ([`TerrainNoise`]) добавляет каменистость; у воды шум
//!    маскируется, чтобы берега были чистыми, но на уступах/стенках каньона
//!    шум работает в полную силу.
//! 4. **Облака точек**: грунт и вода сэмплируются по одной и той же
//!    горизонтальной сетке (шаг тот же на любых наклонах); под водой точек
//!    грунта нет.
//!
//! Для планирования сканирования и режиссуры [`Landscape::points_of_interest`]
//! возвращает важные точки (вершины, центры прудов, водопады, дно каньонов,
//! экстремумы рельефа), а [`Landscape::paths`] — траектории вдоль русел,
//! гребней, берегов и уступов (см. [`landmarks`]).
//!
//! Модуль пригоден и для headless-приложений (`MinimalPlugins`), и для
//! визуализации (см. [`crate::visual`]).

pub mod config;
pub mod curve;
pub mod erosion;
pub mod features;
pub mod landmarks;
pub mod landscape;
pub mod noise;
pub mod preset;
pub mod profile;

pub use config::{BasePlane, GroundMaterial, LandscapeConfig, Longitudinal, TerrainNoise};
pub use curve::{Curve, Nearest, warped_contour, winding_path};
pub use features::{BowlFeature, ChannelFeature, StepFeature, TerrainFeature};
pub use landmarks::{LandscapePath, LandscapePathKind, LandscapePoint, LandscapePointKind};
pub use landscape::{
    FallsCurtain, Heightfield, Landscape, WaterField, channel_falls_curtains, falls_clear_offset,
};
pub use noise::NoiseSampler;
pub use preset::{LandscapePreset, resolve};
pub use profile::Profile;
