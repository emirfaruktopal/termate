use crate::types::{Coord, GameMode, GameOutcome, PieceKind, PlayedMove, Side};
use crate::view::BoardView;

/// Mode-agnostic chess rule engine interface.
pub trait RuleSet: Send + Sync {
    fn mode(&self) -> GameMode;
    fn turn(&self) -> Side;
    fn outcome(&self) -> GameOutcome;
    fn legal_targets_from(&self, from: Coord) -> Vec<Coord>;
    fn needs_promotion(&self, from: Coord, to: Coord) -> bool;
    fn apply_move(
        &mut self,
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
    ) -> Result<PlayedMove, String>;
    fn apply_san_or_uci(&mut self, input: &str) -> Result<PlayedMove, String>;
    fn view_for(&self, viewer: Side) -> BoardView;
    fn history(&self) -> &[PlayedMove];
    fn undo(&mut self) -> bool;
    fn resign(&mut self, loser: Side);
    fn branch_from_ply(&mut self, ply: usize) -> bool;
    fn view_at_ply(&self, ply: usize, viewer: Side) -> Option<BoardView>;
    fn current_fen(&self) -> String;

    /// Advances real-time timers (e.g. Kung-Fu cooldowns, Blindfold peek). Returns true if view changed.
    fn tick_ms(&mut self, _dt_ms: u32) -> bool {
        false
    }

    /// Selects a Roguelike Protocol card (`0..3`).
    fn choose_protocol(&mut self, _idx: usize) -> Result<String, String> {
        Err("Bu modda protokol seçimi yok".to_string())
    }

    /// Triggers a brief peek in Blindfold mode.
    fn trigger_peek(&mut self) -> bool {
        false
    }

    /// Returns the center square of the most recent Atomic explosion, if any.
    fn last_blast_center(&self) -> Option<Coord> {
        None
    }

    /// Returns all legal `(from, to, promo)` moves for `side`.
    fn all_legal_moves_for(&self, side: Side) -> Vec<(Coord, Coord, Option<PieceKind>)> {
        if self.outcome().is_over() || self.turn() != side {
            return Vec::new();
        }
        let view = self.view_for(side);
        let mut moves = Vec::new();
        for (idx, sq) in view.squares.iter().enumerate().take(64) {
            let from = Coord::from_index(idx).expect("0..64");
            if sq.piece.is_some_and(|p| p.side == side) {
                for to in self.legal_targets_from(from) {
                    let promo = if self.needs_promotion(from, to) {
                        Some(PieceKind::Queen)
                    } else {
                        None
                    };
                    moves.push((from, to, promo));
                }
            }
        }
        moves
    }
}
