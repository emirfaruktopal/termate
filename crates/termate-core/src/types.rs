use serde::{Deserialize, Serialize};
use shakmaty::{Color, Role, Square};
use std::fmt;

/// Player side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    White,
    Black,
}

impl Side {
    /// Returns the opposing side.
    pub const fn opposite(self) -> Self {
        match self {
            Side::White => Side::Black,
            Side::Black => Side::White,
        }
    }

    /// Converts to `shakmaty::Color`.
    pub const fn to_shakmaty(self) -> Color {
        match self {
            Side::White => Color::White,
            Side::Black => Color::Black,
        }
    }

    /// Converts from `shakmaty::Color`.
    pub const fn from_shakmaty(c: Color) -> Self {
        match c {
            Color::White => Side::White,
            Color::Black => Side::Black,
        }
    }
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Side::White => write!(f, "White"),
            Side::Black => write!(f, "Black"),
        }
    }
}

/// Chess piece types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PieceKind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl PieceKind {
    /// Standard centipawn value for material balance display.
    pub const fn value_cp(self) -> i32 {
        match self {
            PieceKind::Pawn => 100,
            PieceKind::Knight => 320,
            PieceKind::Bishop => 330,
            PieceKind::Rook => 500,
            PieceKind::Queen => 900,
            PieceKind::King => 0,
        }
    }

    /// Single-letter ASCII notation (uppercase).
    pub const fn letter(self) -> char {
        match self {
            PieceKind::Pawn => 'P',
            PieceKind::Knight => 'N',
            PieceKind::Bishop => 'B',
            PieceKind::Rook => 'R',
            PieceKind::Queen => 'Q',
            PieceKind::King => 'K',
        }
    }

    /// Converts to `shakmaty::Role`.
    pub const fn to_shakmaty(self) -> Role {
        match self {
            PieceKind::Pawn => Role::Pawn,
            PieceKind::Knight => Role::Knight,
            PieceKind::Bishop => Role::Bishop,
            PieceKind::Rook => Role::Rook,
            PieceKind::Queen => Role::Queen,
            PieceKind::King => Role::King,
        }
    }

    /// Converts from `shakmaty::Role`.
    pub const fn from_shakmaty(r: Role) -> Self {
        match r {
            Role::Pawn => PieceKind::Pawn,
            Role::Knight => PieceKind::Knight,
            Role::Bishop => PieceKind::Bishop,
            Role::Rook => PieceKind::Rook,
            Role::Queen => PieceKind::Queen,
            Role::King => PieceKind::King,
        }
    }
}

/// A piece belonging to a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Piece {
    pub side: Side,
    pub kind: PieceKind,
}

impl Piece {
    pub const fn new(side: Side, kind: PieceKind) -> Self {
        Self { side, kind }
    }
}

/// Board coordinate with `file` in `0..8` (`a..h`) and `rank` in `0..8` (`1..8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Coord {
    pub file: u8,
    pub rank: u8,
}

impl Coord {
    /// Creates a new `Coord` if `file < 8` and `rank < 8`.
    pub const fn new(file: u8, rank: u8) -> Option<Self> {
        if file < 8 && rank < 8 {
            Some(Self { file, rank })
        } else {
            None
        }
    }

    /// Returns index in `0..64` (`rank * 8 + file`).
    pub const fn to_index(self) -> usize {
        (self.rank as usize) * 8 + (self.file as usize)
    }

    /// Builds a `Coord` from a `0..64` square index.
    pub const fn from_index(idx: usize) -> Option<Self> {
        if idx < 64 {
            Some(Self {
                file: (idx % 8) as u8,
                rank: (idx / 8) as u8,
            })
        } else {
            None
        }
    }

    /// Parses algebraic coordinate like `"e4"`.
    pub fn from_algebraic(s: &str) -> Option<Self> {
        let bytes = s.trim().as_bytes();
        if bytes.len() != 2 {
            return None;
        }
        let file = bytes[0].to_ascii_lowercase().checked_sub(b'a')?;
        let rank = bytes[1].checked_sub(b'1')?;
        Self::new(file, rank)
    }

    /// Formats as algebraic coordinate like `"e4"`.
    pub fn to_algebraic(self) -> String {
        let f = (b'a' + self.file) as char;
        let r = (b'1' + self.rank) as char;
        format!("{f}{r}")
    }

    /// Converts to `shakmaty::Square`.
    pub fn to_shakmaty(self) -> Square {
        Square::new((self.rank as u32) * 8 + (self.file as u32))
    }

    /// Converts from `shakmaty::Square`.
    pub fn from_shakmaty(sq: Square) -> Self {
        let idx = sq as u8;
        Self {
            file: idx % 8,
            rank: idx / 8,
        }
    }
}

impl fmt::Display for Coord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", (b'a' + self.file) as char, (b'1' + self.rank) as char)
    }
}

/// Supported game modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GameMode {
    Classic,
    Chess960,
    EclipseFog,
    Atomic,
    DuckChess,
    KungFu,
    ProtocolRun,
    Blindfold,
}

impl GameMode {
    pub const fn all() -> [GameMode; 8] {
        [
            GameMode::Classic,
            GameMode::Chess960,
            GameMode::EclipseFog,
            GameMode::Atomic,
            GameMode::DuckChess,
            GameMode::KungFu,
            GameMode::ProtocolRun,
            GameMode::Blindfold,
        ]
    }

    pub const fn label(self) -> &'static str {
        match self {
            GameMode::Classic => "Classic",
            GameMode::Chess960 => "Chess960",
            GameMode::EclipseFog => "Eclipse (Savaş Sisi)",
            GameMode::Atomic => "Atomic (Patlamalı)",
            GameMode::DuckChess => "Duck Chess (Ördek)",
            GameMode::KungFu => "Kung-Fu (Gerçek Zamanlı)",
            GameMode::ProtocolRun => "Protocol Run (Roguelike)",
            GameMode::Blindfold => "Blindfold (Körleme)",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            GameMode::Classic => "Classic",
            GameMode::Chess960 => "Chess960",
            GameMode::EclipseFog => "Eclipse",
            GameMode::Atomic => "Atomic",
            GameMode::DuckChess => "Duck",
            GameMode::KungFu => "Kung-Fu",
            GameMode::ProtocolRun => "Protocol",
            GameMode::Blindfold => "Blindfold",
        }
    }
}

/// Roguelike Protocol Run modifier cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProtocolCard {
    Overclock,
    PhantomPawn,
    EmpLock,
    ShieldedKing,
    ReinforceKnight,
    ReinforceBishop,
    ReinforceRook,
    SniperBishop,
    RewindCharge,
}

impl ProtocolCard {
    pub const fn all() -> [ProtocolCard; 9] {
        [
            ProtocolCard::Overclock,
            ProtocolCard::PhantomPawn,
            ProtocolCard::EmpLock,
            ProtocolCard::ShieldedKing,
            ProtocolCard::ReinforceKnight,
            ProtocolCard::ReinforceBishop,
            ProtocolCard::ReinforceRook,
            ProtocolCard::SniperBishop,
            ProtocolCard::RewindCharge,
        ]
    }

    pub const fn title(self) -> &'static str {
        match self {
            ProtocolCard::Overclock => "OVERCLOCK",
            ProtocolCard::PhantomPawn => "PHANTOM PAWN",
            ProtocolCard::EmpLock => "EMP LOCK",
            ProtocolCard::ShieldedKing => "AEGIS SHIELD",
            ProtocolCard::ReinforceKnight => "+1 AT",
            ProtocolCard::ReinforceBishop => "+1 FİL",
            ProtocolCard::ReinforceRook => "+1 KALE",
            ProtocolCard::SniperBishop => "SNIPER BISHOP",
            ProtocolCard::RewindCharge => "REWIND +1",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            ProtocolCard::Overclock => "Atların tur başına 1 ekstra hamle hakkı kazanır",
            ProtocolCard::PhantomPawn => "Piyonlar önündeki 1 taşın üstünden atlayabilir",
            ProtocolCard::EmpLock => "Taş yediğinde en yakın rakip taşı 2 tur dondurur",
            ProtocolCard::ShieldedKing => "Şahın dalga başına 1 ölümcül saldırıyı engeller",
            ProtocolCard::ReinforceKnight => "Orduna hemen bir At eklenir",
            ProtocolCard::ReinforceBishop => "Orduna hemen bir Fil eklenir",
            ProtocolCard::ReinforceRook => "Orduna hemen bir Kale eklenir",
            ProtocolCard::SniperBishop => "Fillerin kendi taşlarının içinden geçebilir",
            ProtocolCard::RewindCharge => "+1 geri sarma (Undo) hakkı verir",
        }
    }
}

/// Input representation for making a move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveInput {
    CoordPair {
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
    },
    San(String),
}

/// Record of a completed ply in move history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayedMove {
    pub ply: usize,
    pub san: String,
    pub uci: String,
    pub from: Coord,
    pub to: Coord,
    pub captured: Option<Piece>,
    pub is_check: bool,
    pub is_castle: bool,
    pub is_promotion: bool,
    pub fen_after: String,
}

/// Outcome of the current match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameOutcome {
    Ongoing,
    Checkmate(Side),
    Stalemate,
    DrawInsufficientMaterial,
    DrawRepetition,
    DrawFiftyMove,
    Resigned(Side),
}

impl GameOutcome {
    pub const fn is_over(self) -> bool {
        !matches!(self, GameOutcome::Ongoing)
    }

    pub fn summary(self) -> String {
        match self {
            GameOutcome::Ongoing => "Game in progress".to_string(),
            GameOutcome::Checkmate(winner) => format!("Checkmate — {winner} wins!"),
            GameOutcome::Stalemate => "Draw by Stalemate".to_string(),
            GameOutcome::DrawInsufficientMaterial => "Draw — Insufficient Material".to_string(),
            GameOutcome::DrawRepetition => "Draw — Threefold Repetition".to_string(),
            GameOutcome::DrawFiftyMove => "Draw — Fifty-Move Rule".to_string(),
            GameOutcome::Resigned(winner) => format!("Resignation — {winner} wins!"),
        }
    }
}
