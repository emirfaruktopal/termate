use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use std::time::Instant;
use tachyonfx::{fx, Duration as FxDuration, EffectManager, Interpolation, Motion};

/// Manages 60 FPS `tachyonfx` terminal shader animations on top of `Frame::buffer_mut()`.
pub struct EffectsEngine {
    manager: EffectManager<u32>,
    last_tick: Instant,
}

impl Default for EffectsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl EffectsEngine {
    pub fn new() -> Self {
        Self {
            manager: EffectManager::default(),
            last_tick: Instant::now(),
        }
    }

    /// Subtle smooth highlight sweep when a piece arrives on `sq_rect`.
    pub fn on_move(&mut self, sq_rect: Rect) {
        if sq_rect.width == 0 || sq_rect.height == 0 {
            return;
        }
        let fx = fx::hsl_shift(
            None,
            Some([0.0, 22.0, 14.0]),
            (280, Interpolation::SineOut),
        )
        .with_area(sq_rect);
        self.manager.add_effect(fx);
    }

    /// Dramatic flash + dissolve burst when a piece is captured.
    pub fn on_capture(&mut self, sq_rect: Rect) {
        if sq_rect.width == 0 || sq_rect.height == 0 {
            return;
        }
        let fx = fx::sequence(&[
            fx::fade_from(
                Color::Rgb(255, 220, 120),
                Color::Rgb(235, 74, 95),
                (160, Interpolation::QuadOut),
            ),
            fx::coalesce((220, Interpolation::CubicOut)),
        ])
        .with_area(sq_rect);
        self.manager.add_effect(fx);
    }

    /// 3x3 fiery shockwave for Atomic Chess explosions.
    pub fn on_explosion(&mut self, blast_rect: Rect) {
        if blast_rect.width == 0 || blast_rect.height == 0 {
            return;
        }
        let fx = fx::sequence(&[
            fx::fade_from(
                Color::Rgb(255, 245, 160),
                Color::Rgb(255, 92, 36),
                (220, Interpolation::QuadOut),
            ),
            fx::coalesce((280, Interpolation::CubicOut)),
        ])
        .with_area(blast_rect);
        self.manager.add_effect(fx);
    }

    /// Crimson shockwave pulse on the checked king's square.
    pub fn on_check(&mut self, king_rect: Rect) {
        if king_rect.width == 0 || king_rect.height == 0 {
            return;
        }
        let fx = fx::ping_pong(
            fx::fade_from(
                Color::Rgb(255, 190, 190),
                Color::Rgb(190, 34, 56),
                (260, Interpolation::SineInOut),
            )
            .with_area(king_rect),
        );
        self.manager.add_effect(fx);
    }

    /// Sleek sweep-in transition when entering Menu or Game screen.
    pub fn on_screen_transition(&mut self, area: Rect) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let fx = fx::sweep_in(
            Motion::LeftToRight,
            10,
            0,
            Color::Rgb(13, 16, 23),
            (280, Interpolation::CubicOut),
        )
        .with_area(area);
        self.manager.add_effect(fx);
    }

    /// Advances and applies active shader effects to the rendered buffer.
    pub fn process(&mut self, buf: &mut Buffer, area: Rect) {
        let now = Instant::now();
        let elapsed_ms = now.duration_since(self.last_tick).as_millis().min(100) as u32;
        self.last_tick = now;
        let dt = FxDuration::from_millis(elapsed_ms.max(1));
        self.manager.process_effects(dt, buf, area);
    }
}
