use crate::custom_board::{
    compute_custom_captures, needs_pawn_promo, parse_uci_like, CustomBoard, MoveOpts,
};
use crate::ruleset::RuleSet;
use crate::types::{Coord, GameMode, GameOutcome, Piece, PieceKind, PlayedMove, Side};
use crate::view::{BoardView, SquareView, Visibility};

/// Real-time cooldown durations per piece kind (milliseconds).
pub const fn cooldown_for_kind(kind: PieceKind) -> u32 {
    match kind {
        PieceKind::Pawn => 1500,
        PieceKind::Knight => 2400,
        PieceKind::Bishop => 2600,
        PieceKind::Rook => 3200,
        PieceKind::Queen => 4500,
        PieceKind::King => 2200,
    }
}

/// Kung-Fu Chess: Real-time chess with no turns and per-piece cooldown timers.
pub struct KungFuRuleSet {
    start_board: CustomBoard,
    board: CustomBoard,
    cooldown_ms: [u32; 64],
    human_side: Option<Side>,
    outcome: GameOutcome,
    history: Vec<PlayedMove>,
    last_move: Option<(Coord, Coord)>,
}

impl KungFuRuleSet {
    pub fn new(human_side: Option<Side>) -> Self {
        let start = CustomBoard::standard_initial();
        Self {
            start_board: start.clone(),
            board: start,
            cooldown_ms: [0; 64],
            human_side,
            outcome: GameOutcome::Ongoing,
            history: Vec::new(),
            last_move: None,
        }
    }

    fn opts() -> MoveOpts {
        MoveOpts {
            duck: None,
            allow_king_capture: true,
            phantom_pawn_side: None,
            sniper_bishop_side: None,
        }
    }
}

impl RuleSet for KungFuRuleSet {
    fn mode(&self) -> GameMode {
        GameMode::KungFu
    }

    fn turn(&self) -> Side {
        self.human_side.unwrap_or(Side::White)
    }

    fn outcome(&self) -> GameOutcome {
        self.outcome
    }

    fn tick_ms(&mut self, dt_ms: u32) -> bool {
        if self.outcome.is_over() {
            return false;
        }
        let mut changed = false;
        for cd in &mut self.cooldown_ms {
            if *cd > 0 {
                *cd = cd.saturating_sub(dt_ms);
                changed = true;
            }
        }
        changed
    }

    fn legal_targets_from(&self, from: Coord) -> Vec<Coord> {
        if self.outcome.is_over() {
            return Vec::new();
        }
        let idx = from.to_index();
        if self.cooldown_ms[idx] > 0 {
            return Vec::new();
        }
        let Some(p) = self.board.at(from) else {
            return Vec::new();
        };
        if let Some(human) = self.human_side {
            if p.side != human {
                return Vec::new();
            }
        }
        self.board.pseudo_targets(from, Self::opts())
    }

    fn all_legal_moves_for(&self, side: Side) -> Vec<(Coord, Coord, Option<PieceKind>)> {
        if self.outcome.is_over() {
            return Vec::new();
        }
        let mut moves = Vec::new();
        for idx in 0..64 {
            if self.cooldown_ms[idx] > 0 {
                continue;
            }
            let from = Coord::from_index(idx).unwrap();
            if self.board.cells[idx].is_some_and(|p| p.side == side) {
                for to in self.board.pseudo_targets(from, Self::opts()) {
                    let promo = self
                        .board
                        .at(from)
                        .filter(|p| needs_pawn_promo(*p, to))
                        .map(|_| PieceKind::Queen);
                    moves.push((from, to, promo));
                }
            }
        }
        moves
    }

    fn needs_promotion(&self, from: Coord, to: Coord) -> bool {
        self.board
            .at(from)
            .is_some_and(|p| self.cooldown_ms[from.to_index()] == 0 && needs_pawn_promo(p, to))
    }

    fn apply_move(
        &mut self,
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
    ) -> Result<PlayedMove, String> {
        if self.outcome.is_over() {
            return Err("Oyun bitti".to_string());
        }
        if self.cooldown_ms[from.to_index()] > 0 {
            return Err("Bu taş henüz bekleme süresinde!".to_string());
        }
        let piece = self
            .board
            .at(from)
            .ok_or_else(|| "Karede taş yok".to_string())?;
        if !self.board.pseudo_targets(from, Self::opts()).contains(&to) {
            return Err(format!("Geçersiz hamle: {from} -> {to}"));
        }

        let captured = self.board.at(to);
        let is_promo = needs_pawn_promo(piece, to);
        let placed = if is_promo {
            Piece::new(piece.side, promotion.unwrap_or(PieceKind::Queen))
        } else {
            piece
        };

        self.board.set(from, None);
        self.cooldown_ms[from.to_index()] = 0;
        self.board.set(to, Some(placed));
        self.cooldown_ms[to.to_index()] = cooldown_for_kind(placed.kind);
        self.last_move = Some((from, to));

        if captured.is_some_and(|c| c.kind == PieceKind::King) {
            self.outcome = GameOutcome::Checkmate(piece.side);
        }

        let ply = self.history.len() + 1;
        let fen_after = self.board.to_fen(piece.side.opposite(), ply);
        let san = if captured.is_some() {
            format!("{}{from}x{to}", piece.kind.letter())
        } else {
            format!("{}{from}-{to}", piece.kind.letter())
        };

        let played = PlayedMove {
            ply,
            san,
            uci: format!("{from}{to}"),
            from,
            to,
            captured,
            is_check: false,
            is_castle: false,
            is_promotion: is_promo,
            fen_after,
        };
        self.history.push(played.clone());
        Ok(played)
    }

    fn apply_san_or_uci(&mut self, input: &str) -> Result<PlayedMove, String> {
        let (from, to, promo) =
            parse_uci_like(input).ok_or_else(|| "Koordinat yazın (örn: e2e4)".to_string())?;
        self.apply_move(from, to, promo)
    }

    fn view_for(&self, _viewer: Side) -> BoardView {
        let mut squares = Vec::with_capacity(64);
        for idx in 0..64 {
            let coord = Coord::from_index(idx).unwrap();
            let piece = self.board.cells[idx];
            let w_att = self.board.attackers_at(coord, Side::White, Self::opts());
            let b_att = self.board.attackers_at(coord, Side::Black, Self::opts());
            let cooldown_pct = if self.cooldown_ms[idx] > 0 {
                let max_cd = piece
                    .map(|p| cooldown_for_kind(p.kind))
                    .unwrap_or(2000)
                    .max(1);
                Some(((self.cooldown_ms[idx] * 100) / max_cd).clamp(1, 100) as u8)
            } else {
                None
            };

            squares.push(SquareView {
                coord,
                piece,
                visibility: Visibility::Visible,
                white_attackers: w_att,
                black_attackers: b_att,
                heat: w_att as i8 - b_att as i8,
                is_last_from: self.last_move.is_some_and(|(f, _)| f == coord),
                is_last_to: self.last_move.is_some_and(|(_, t)| t == coord),
                is_check_king: false,
                effects: Vec::new(),
                has_duck: false,
                cooldown_pct,
                is_blast_zone: false,
            });
        }

        let (cap_w, cap_b, mat) = compute_custom_captures(&self.start_board, &self.board);
        BoardView {
            squares,
            turn: self.turn(),
            in_check: false,
            outcome: self.outcome,
            captured_by_white: cap_w,
            captured_by_black: cap_b,
            material_balance: mat,
            opening_name: Some("Kung-Fu: Gerçek Zamanlı (Sıra Yok!)".to_string()),
            fen: self.current_fen(),
            status_banner: Some(
                "Sıra yok! Cooldown'ı dolan her taşını anında oynatabilirsin".to_string(),
            ),
            active_protocols: Vec::new(),
            awaiting_duck_placement: false,
            protocol_choices: Vec::new(),
            wave_info: None,
        }
    }

    fn history(&self) -> &[PlayedMove] {
        &self.history
    }

    fn undo(&mut self) -> bool {
        false
    }

    fn resign(&mut self, loser: Side) {
        if !self.outcome.is_over() {
            self.outcome = GameOutcome::Resigned(loser.opposite());
        }
    }

    fn branch_from_ply(&mut self, _ply: usize) -> bool {
        false
    }

    fn view_at_ply(&self, _ply: usize, viewer: Side) -> Option<BoardView> {
        Some(self.view_for(viewer))
    }

    fn current_fen(&self) -> String {
        self.board.to_fen(self.turn(), self.history.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kungfu_piece_enters_cooldown_and_recovers_after_tick() {
        let mut game = KungFuRuleSet::new(Some(Side::White));
        let e2 = Coord::from_algebraic("e2").unwrap();
        let e4 = Coord::from_algebraic("e4").unwrap();
        game.apply_move(e2, e4, None).unwrap();

        // Pawn on e4 is now cooling down -> cannot move yet
        assert!(game.legal_targets_from(e4).is_empty());
        assert!(game.view_for(Side::White).at(e4).cooldown_pct.is_some());

        // Advance time by 1600ms -> ready again!
        assert!(game.tick_ms(1600));
        assert!(game.view_for(Side::White).at(e4).cooldown_pct.is_none());
        assert!(!game.legal_targets_from(e4).is_empty());
    }
}
