//! Режим отладочной визуализации генераторов.
//!
//! Включается/выключается по `Ctrl+D` (см. [`GenerationControlsPlugin`](super::controls::GenerationControlsPlugin)).
//! Когда режим включён, визуализации генераторов рисуют важные точки, стороны
//! объектов и траектории через gizmos поверх основного вида — независимо от
//! [`ViewMode`](super::view_modes::ViewMode).

use bevy::prelude::*;

/// Состояние отладочной визуализации.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DebugMode(pub bool);

impl DebugMode {
    /// Включённый режим отладки.
    pub const ON: Self = Self(true);
    /// Выключенный режим отладки (обычное состояние).
    pub const OFF: Self = Self(false);

    /// Противоположное состояние.
    pub fn toggled(self) -> Self {
        Self(!self.0)
    }

    /// Включён ли режим отладки.
    pub fn is_enabled(self) -> bool {
        self.0
    }
}

/// Броадкаст о смене режима отладки по `Ctrl+D`.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DebugModeToggle;
