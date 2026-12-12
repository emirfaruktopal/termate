use crate::pieces::PieceStyle;
use crate::theme::{Theme, THEMES};
use ratatui::style::Color;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use termate_ai::AiEngineKind;

/// Default artificial thinking delay (ms) so AI replies feel natural to follow.
pub const DEFAULT_AI_MOVE_DELAY_MS: u64 = 650;
/// Maximum configurable artificial AI move delay (ms).
pub const MAX_AI_MOVE_DELAY_MS: u64 = 5_000;

/// Controls when the live evaluation bar is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalBarSetting {
    /// Only in supported modes (Classic/Chess960), respecting fair-play defaults.
    Auto,
    /// In supported modes, even in P2P player games (never in hidden-info variants).
    Always,
    /// Never show the evaluation bar.
    Never,
}

impl EvalBarSetting {
    pub const fn as_config_str(self) -> &'static str {
        match self {
            EvalBarSetting::Auto => "auto",
            EvalBarSetting::Always => "on",
            EvalBarSetting::Never => "off",
        }
    }

    pub fn from_config_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "on" | "always" | "acik" | "açık" => EvalBarSetting::Always,
            "off" | "never" | "kapali" | "kapalı" => EvalBarSetting::Never,
            _ => EvalBarSetting::Auto,
        }
    }
}

/// Persistent user configuration stored at `~/.config/termate/config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppConfig {
    pub theme_idx: usize,
    pub piece_style: String,
    pub muted: bool,
    pub commentator_enabled: bool,
    pub assist_enabled: bool,
    pub light_sq_hex: Option<String>,
    pub dark_sq_hex: Option<String>,
    pub ai_move_delay_ms: u64,
    pub ai_engine: String,
    pub stockfish_path: Option<String>,
    pub eval_bar: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme_idx: 0,
            piece_style: "halfblock".to_string(),
            muted: false,
            commentator_enabled: true,
            assist_enabled: true,
            light_sq_hex: None,
            dark_sq_hex: None,
            ai_move_delay_ms: DEFAULT_AI_MOVE_DELAY_MS,
            ai_engine: AiEngineKind::Builtin.as_config_str().to_string(),
            stockfish_path: None,
            eval_bar: EvalBarSetting::Auto.as_config_str().to_string(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("termate").join("config.toml"))
    }

    pub fn stats_path() -> Option<PathBuf> {
        dirs::data_local_dir().map(|d| d.join("termate").join("stats.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(content) = toml::to_string_pretty(self) {
            let _ = std::fs::write(path, content);
        }
    }

    pub fn parsed_piece_style(&self) -> PieceStyle {
        match self.piece_style.to_ascii_lowercase().as_str() {
            "labeled" | "halfblock_labeled" => PieceStyle::HalfBlockLabeled,
            "unicode" => PieceStyle::Unicode,
            "minimal" => PieceStyle::Minimal,
            _ => PieceStyle::HalfBlock,
        }
    }

    pub fn set_piece_style(&mut self, style: PieceStyle) {
        self.piece_style = match style {
            PieceStyle::HalfBlock => "halfblock",
            PieceStyle::HalfBlockLabeled => "labeled",
            PieceStyle::Unicode => "unicode",
            PieceStyle::Minimal => "minimal",
        }
        .to_string();
    }

    pub fn parsed_ai_engine(&self) -> AiEngineKind {
        AiEngineKind::from_config_str(&self.ai_engine)
    }

    pub fn set_ai_engine(&mut self, engine: AiEngineKind) {
        self.ai_engine = engine.as_config_str().to_string();
    }

    pub fn parsed_eval_bar(&self) -> EvalBarSetting {
        EvalBarSetting::from_config_str(&self.eval_bar)
    }

    pub fn set_eval_bar(&mut self, setting: EvalBarSetting) {
        self.eval_bar = setting.as_config_str().to_string();
    }

    pub fn resolved_theme(&self, theme_idx: usize) -> Theme {
        let mut theme = THEMES[theme_idx % THEMES.len()];
        if let Some(hex) = &self.light_sq_hex {
            if let Some(c) = parse_hex_color(hex) {
                theme.light_sq = c;
            }
        }
        if let Some(hex) = &self.dark_sq_hex {
            if let Some(c) = parse_hex_color(hex) {
                theme.dark_sq = c;
            }
        }
        theme
    }
}

pub fn parse_hex_color(s: &str) -> Option<Color> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color::Rgb(r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_toml_roundtrip_and_hex_override() {
        let mut cfg = AppConfig {
            theme_idx: 1,
            light_sq_hex: Some("#abcdef".to_string()),
            ai_move_delay_ms: 850,
            ..Default::default()
        };
        cfg.set_piece_style(PieceStyle::HalfBlockLabeled);
        cfg.set_eval_bar(EvalBarSetting::Always);
        let toml_str = toml::to_string_pretty(&cfg).unwrap();
        let decoded: AppConfig = toml::from_str(&toml_str).unwrap();
        assert_eq!(decoded, cfg);
        assert_eq!(decoded.ai_move_delay_ms, 850);
        assert_eq!(decoded.parsed_piece_style(), PieceStyle::HalfBlockLabeled);
        assert_eq!(decoded.parsed_eval_bar(), EvalBarSetting::Always);
        assert_eq!(
            decoded.resolved_theme(1).light_sq,
            Color::Rgb(0xab, 0xcd, 0xef)
        );
    }

    #[test]
    fn legacy_config_without_ai_delay_uses_default() {
        let legacy = "theme_idx = 2\nmuted = true\n";
        let decoded: AppConfig = toml::from_str(legacy).unwrap();
        assert_eq!(decoded.theme_idx, 2);
        assert!(decoded.muted);
        assert_eq!(decoded.ai_move_delay_ms, DEFAULT_AI_MOVE_DELAY_MS);
        assert_eq!(decoded.parsed_ai_engine(), AiEngineKind::Builtin);
        assert!(decoded.stockfish_path.is_none());
        assert_eq!(decoded.parsed_eval_bar(), EvalBarSetting::Auto);
    }

    #[test]
    fn eval_bar_setting_parses_aliases() {
        assert_eq!(
            EvalBarSetting::from_config_str("on"),
            EvalBarSetting::Always
        );
        assert_eq!(
            EvalBarSetting::from_config_str(" Kapalı "),
            EvalBarSetting::Never
        );
        assert_eq!(
            EvalBarSetting::from_config_str("garbage"),
            EvalBarSetting::Auto
        );
    }
}
