use crate::ruleset::RuleSet;
use crate::standard::StandardRuleSet;
use crate::types::{Coord, GameMode, GameOutcome, PieceKind, PlayedMove, Side};
use crate::view::BoardView;

/// Blindfold Chess: hides pieces after ply 4 unless a temporary 1.5s Peek is active.
pub struct BlindfoldRuleSet {
    inner: StandardRuleSet,
    peek_ms_left: u32,
    peeks_remaining: u8,
}

impl Default for BlindfoldRuleSet {
    fn default() -> Self {
        Self::new()
    }
}

impl BlindfoldRuleSet {
    pub fn new() -> Self {
        Self {
            inner: StandardRuleSet::new_classic(),
            peek_ms_left: 0,
            peeks_remaining: 3,
        }
    }

    fn apply_mask(&self, mut view: BoardView) -> BoardView {
        let hide = self.history().len() >= 4
            && self.peek_ms_left == 0
            && !view.outcome.is_over();
        if hide {
            for sq in &mut view.squares {
                // Do not mark these squares as Fog: a fog glyph would still reveal
                // exactly which squares hold pieces. Blindfold should look like an
                // empty board.
                sq.piece = None;
                sq.white_attackers = 0;
                sq.black_attackers = 0;
                sq.heat = 0;
                sq.is_last_from = false;
                sq.is_last_to = false;
                sq.is_check_king = false;
                sq.effects.clear();
                sq.has_duck = false;
                sq.cooldown_pct = None;
                sq.is_blast_zone = false;
            }
            view.captured_by_white.clear();
            view.captured_by_black.clear();
            view.material_balance = 0;
        }
        view.opening_name = Some(format!(
            "Blindfold • Peek Hakkı: {}",
            self.peeks_remaining
        ));
        view.status_banner = Some(if self.peek_ms_left > 0 {
            "PEEK AKTİF! Tahtayı aklında tut...".to_string()
        } else if hide {
            "KÖRLEME AKTİF (v: 1.5sn Peek — Taşlar gizli)".to_string()
        } else {
            format!(
                "4. hamleden sonra taşlar gizlenir (Kalan Peek: {})",
                self.peeks_remaining
            )
        });
        view
    }
}

impl RuleSet for BlindfoldRuleSet {
    fn mode(&self) -> GameMode {
        GameMode::Blindfold
    }

    fn turn(&self) -> Side {
        self.inner.turn()
    }

    fn outcome(&self) -> GameOutcome {
        self.inner.outcome()
    }

    fn tick_ms(&mut self, dt_ms: u32) -> bool {
        if self.peek_ms_left > 0 {
            self.peek_ms_left = self.peek_ms_left.saturating_sub(dt_ms);
            return self.peek_ms_left == 0;
        }
        false
    }

    fn trigger_peek(&mut self) -> bool {
        if self.peeks_remaining == 0 || self.peek_ms_left > 0 {
            return false;
        }
        self.peeks_remaining -= 1;
        self.peek_ms_left = 1500;
        true
    }

    fn legal_targets_from(&self, from: Coord) -> Vec<Coord> {
        self.inner.legal_targets_from(from)
    }

    fn needs_promotion(&self, from: Coord, to: Coord) -> bool {
        self.inner.needs_promotion(from, to)
    }

    fn apply_move(
        &mut self,
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
    ) -> Result<PlayedMove, String> {
        self.inner.apply_move(from, to, promotion)
    }

    fn apply_san_or_uci(&mut self, input: &str) -> Result<PlayedMove, String> {
        self.inner.apply_san_or_uci(input)
    }

    fn view_for(&self, viewer: Side) -> BoardView {
        self.apply_mask(self.inner.view_for(viewer))
    }

    fn history(&self) -> &[PlayedMove] {
        self.inner.history()
    }

    fn undo(&mut self) -> bool {
        self.inner.undo()
    }

    fn resign(&mut self, loser: Side) {
        self.inner.resign(loser);
    }

    fn branch_from_ply(&mut self, ply: usize) -> bool {
        self.inner.branch_from_ply(ply)
    }

    fn view_at_ply(&self, ply: usize, viewer: Side) -> Option<BoardView> {
        self.inner.view_at_ply(ply, viewer).map(|v| self.apply_mask(v))
    }

    fn current_fen(&self) -> String {
        self.inner.current_fen()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Visibility;

    #[test]
    fn blindfold_hides_after_ply_4_and_peek_reveals_temporarily() {
        let mut game = BlindfoldRuleSet::new();
        for mv in ["e4", "e5", "Nf3", "Nc6"] {
            game.apply_san_or_uci(mv).unwrap();
        }
        let hidden = game.view_for(Side::White);
        assert!(hidden.squares.iter().all(|s| s.piece.is_none()));
        assert!(hidden
            .squares
            .iter()
            .all(|s| s.visibility == Visibility::Visible));
        assert!(hidden
            .squares
            .iter()
            .all(|s| s.white_attackers == 0 && s.black_attackers == 0 && s.heat == 0));
        assert!(hidden
            .squares
            .iter()
            .all(|s| !s.is_last_from && !s.is_last_to && !s.is_check_king));
        assert!(hidden.captured_by_white.is_empty());
        assert!(hidden.captured_by_black.is_empty());
        assert_eq!(hidden.material_balance, 0);

        assert!(game.trigger_peek());
        let peeked = game.view_for(Side::White);
        assert!(peeked.squares.iter().any(|s| s.piece.is_some()));

        assert!(game.tick_ms(1600));
        let hidden_again = game.view_for(Side::White);
        assert!(hidden_again.squares.iter().all(|s| s.piece.is_none()));
    }

    #[test]
    fn blindfold_mask_hides_captures_and_material() {
        let mut game = BlindfoldRuleSet::new();
        for mv in ["e4", "d5", "exd5", "Qxd5"] {
            game.apply_san_or_uci(mv).unwrap();
        }
        let hidden = game.view_for(Side::White);
        assert!(hidden.captured_by_white.is_empty());
        assert!(hidden.captured_by_black.is_empty());
        assert_eq!(hidden.material_balance, 0);

        assert!(game.trigger_peek());
        let peeked = game.view_for(Side::White);
        assert!(!peeked.captured_by_white.is_empty() || !peeked.captured_by_black.is_empty());
    }
}
