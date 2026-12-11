use crate::types::{Coord, GameOutcome, Piece, PieceKind, ProtocolCard, Side};
use serde::{Deserialize, Serialize};

/// Visibility state of a square for the current viewer (ready for Fog of War).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Visibility {
    Visible,
    RadarPing,
    Fog,
}

/// Special status modifiers on a square (ready for Protocol Run roguelike).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileEffect {
    Frozen(u8),
    Shielded,
}

/// Unified per-square snapshot consumed by UI and network layers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SquareView {
    pub coord: Coord,
    pub piece: Option<Piece>,
    pub visibility: Visibility,
    pub white_attackers: u8,
    pub black_attackers: u8,
    pub heat: i8,
    pub is_last_from: bool,
    pub is_last_to: bool,
    pub is_check_king: bool,
    pub effects: Vec<TileEffect>,
    pub has_duck: bool,
    pub cooldown_pct: Option<u8>,
    pub is_blast_zone: bool,
}

/// Unified 64-square board snapshot decoupled from any specific rule backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardView {
    pub squares: Vec<SquareView>,
    pub turn: Side,
    pub in_check: bool,
    pub outcome: GameOutcome,
    pub captured_by_white: Vec<PieceKind>,
    pub captured_by_black: Vec<PieceKind>,
    pub material_balance: i32,
    pub opening_name: Option<String>,
    pub fen: String,
    pub status_banner: Option<String>,
    pub active_protocols: Vec<String>,
    pub awaiting_duck_placement: bool,
    pub protocol_choices: Vec<ProtocolCard>,
    pub wave_info: Option<(u8, u8)>,
}

impl BoardView {
    /// Returns the `SquareView` at `coord`.
    pub fn at(&self, coord: Coord) -> &SquareView {
        &self.squares[coord.to_index()]
    }
}
