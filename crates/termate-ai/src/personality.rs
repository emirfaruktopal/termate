use serde::{Deserialize, Serialize};

/// Selectable chess engine backend for standard turn-based modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AiEngineKind {
    #[default]
    Builtin,
    Stockfish,
}

impl AiEngineKind {
    pub const fn label(self) -> &'static str {
        match self {
            AiEngineKind::Builtin => "Dahili Rust AI",
            AiEngineKind::Stockfish => "Stockfish (UCI)",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            AiEngineKind::Builtin => "Rust AI",
            AiEngineKind::Stockfish => "Stockfish",
        }
    }

    pub const fn as_config_str(self) -> &'static str {
        match self {
            AiEngineKind::Builtin => "builtin",
            AiEngineKind::Stockfish => "stockfish",
        }
    }

    pub fn from_config_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "stockfish" | "sf" | "uci" => AiEngineKind::Stockfish,
            _ => AiEngineKind::Builtin,
        }
    }
}

/// AI play style profiles that alter evaluation weights and move selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AiPersonality {
    /// Pushes pieces forward, targets the enemy king zone, avoids draws.
    Aggressive,
    /// Favors solid pawn structure, king safety, and bishop pair.
    Solid,
    /// Seeks tactical tension and adds controlled variety among top moves.
    Chaotic,
}

impl AiPersonality {
    pub const fn all() -> [AiPersonality; 3] {
        [
            AiPersonality::Aggressive,
            AiPersonality::Solid,
            AiPersonality::Chaotic,
        ]
    }

    pub const fn label(self) -> &'static str {
        match self {
            AiPersonality::Aggressive => "Aggressive (Gambitçı)",
            AiPersonality::Solid => "Solid (Sağlamcı)",
            AiPersonality::Chaotic => "Chaotic (Tuzakçı)",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            AiPersonality::Aggressive => "Aggressive",
            AiPersonality::Solid => "Solid",
            AiPersonality::Chaotic => "Chaotic",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            AiPersonality::Aggressive => "Saldırgan: Şaha baskı kurar, fedalardan çekinmez",
            AiPersonality::Solid => "Dengeli: Güvenli şah, sağlam piyon yapısı arar",
            AiPersonality::Chaotic => "Öngörülemez: Karmaşık taktikler ve sürpriz varyantlar",
        }
    }
}

/// Engine search depth and time limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AiDifficulty {
    Level1,
    Level2,
    Level3,
    Level4,
}

impl AiDifficulty {
    pub const fn all() -> [AiDifficulty; 4] {
        [
            AiDifficulty::Level1,
            AiDifficulty::Level2,
            AiDifficulty::Level3,
            AiDifficulty::Level4,
        ]
    }

    pub const fn label(self) -> &'static str {
        match self {
            AiDifficulty::Level1 => "Lv.1 Acemi",
            AiDifficulty::Level2 => "Lv.2 Kulüp",
            AiDifficulty::Level3 => "Lv.3 Usta",
            AiDifficulty::Level4 => "Lv.4 Büyükusta",
        }
    }

    pub const fn stockfish_label(self) -> &'static str {
        match self {
            AiDifficulty::Level1 => "Lv.1 Acemi (Skill 1)",
            AiDifficulty::Level2 => "Lv.2 Kulüp (1500 Elo)",
            AiDifficulty::Level3 => "Lv.3 Usta (2200 Elo)",
            AiDifficulty::Level4 => "Lv.4 Büyükusta (Tam Güç)",
        }
    }

    pub const fn max_depth(self) -> u8 {
        match self {
            AiDifficulty::Level1 => 1,
            AiDifficulty::Level2 => 2,
            AiDifficulty::Level3 => 3,
            AiDifficulty::Level4 => 4,
        }
    }

    pub const fn time_budget_ms(self) -> u64 {
        match self {
            AiDifficulty::Level1 => 150,
            AiDifficulty::Level2 => 350,
            AiDifficulty::Level3 => 750,
            AiDifficulty::Level4 => 1200,
        }
    }

    /// Random noise window in centipawns for weaker levels so they feel human.
    pub const fn noise_cp(self) -> i32 {
        match self {
            AiDifficulty::Level1 => 90,
            AiDifficulty::Level2 => 25,
            AiDifficulty::Level3 => 8,
            AiDifficulty::Level4 => 0,
        }
    }
}
