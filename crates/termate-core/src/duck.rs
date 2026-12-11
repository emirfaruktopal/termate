use crate::custom_board::{
    compute_custom_captures, needs_pawn_promo, parse_uci_like, CustomBoard, MoveOpts,
};
use crate::ruleset::RuleSet;
use crate::types::{Coord, GameMode, GameOutcome, Piece, PieceKind, PlayedMove, Side};
use crate::view::{BoardView, SquareView, Visibility};

#[derive(Clone)]
struct DuckState {
    board: CustomBoard,
    duck: Option<Coord>,
    turn: Side,
    awaiting_duck: bool,
    outcome: GameOutcome,
}

/// Duck Chess: move a piece, then place the blocking rubber Duck on any empty square.
pub struct DuckRuleSet {
    start_board: CustomBoard,
    states: Vec<DuckState>,
    history: Vec<PlayedMove>,
}

impl Default for DuckRuleSet {
    fn default() -> Self {
        Self::new()
    }
}

impl DuckRuleSet {
    pub fn new() -> Self {
        let start = CustomBoard::standard_initial();
        Self {
            start_board: start.clone(),
            states: vec![DuckState {
                board: start,
                duck: None,
                turn: Side::White,
                awaiting_duck: false,
                outcome: GameOutcome::Ongoing,
            }],
            history: Vec::new(),
        }
    }

    fn current(&self) -> &DuckState {
        self.states.last().expect("Duck always has initial state")
    }

    fn opts(duck: Option<Coord>) -> MoveOpts {
        MoveOpts {
            duck,
            allow_king_capture: true,
            phantom_pawn_side: None,
            sniper_bishop_side: None,
        }
    }

    pub fn is_awaiting_duck(&self) -> bool {
        self.current().awaiting_duck
    }

    /// Places the Duck onto `target` when `awaiting_duck == true`.
    pub fn place_duck(&mut self, target: Coord) -> Result<(), String> {
        let cur = self.current().clone();
        if cur.outcome.is_over() {
            return Err("Oyun bitti".to_string());
        }
        if !cur.awaiting_duck {
            return Err("Önce taş oynayın".to_string());
        }
        if cur.board.at(target).is_some() || cur.duck == Some(target) {
            return Err("Ördeği boş ve farklı bir kareye koymalısın".to_string());
        }

        let next_turn = cur.turn.opposite();
        if let Some(last_move) = self.history.last_mut() {
            last_move.san = format!("{} @🦆{target}", last_move.san);
        }
        self.states.push(DuckState {
            board: cur.board,
            duck: Some(target),
            turn: next_turn,
            awaiting_duck: false,
            outcome: GameOutcome::Ongoing,
        });
        Ok(())
    }

    fn build_view(&self, ply: usize) -> BoardView {
        let state = &self.states[ply];
        let last_move = if ply > 0 {
            self.history.get(ply - 1)
        } else {
            None
        };
        let opts = Self::opts(state.duck);

        let mut squares = Vec::with_capacity(64);
        for idx in 0..64 {
            let coord = Coord::from_index(idx).unwrap();
            let piece = state.board.cells[idx];
            let w_att = state.board.attackers_at(coord, Side::White, opts);
            let b_att = state.board.attackers_at(coord, Side::Black, opts);

            squares.push(SquareView {
                coord,
                piece,
                visibility: Visibility::Visible,
                white_attackers: w_att,
                black_attackers: b_att,
                heat: w_att as i8 - b_att as i8,
                is_last_from: last_move.is_some_and(|m| m.from == coord),
                is_last_to: last_move.is_some_and(|m| m.to == coord),
                is_check_king: false,
                effects: Vec::new(),
                has_duck: state.duck == Some(coord),
                cooldown_pct: None,
                is_blast_zone: false,
            });
        }

        let (cap_w, cap_b, mat) = compute_custom_captures(&self.start_board, &state.board);
        let banner = if state.awaiting_duck {
            Some("ÖRDEK AŞAMASI: Boş bir kare seçip Ördeği (🦆) yerleştir!".to_string())
        } else {
            Some("Taş oyna, ardından Ördeği engel olarak boş kareye koy".to_string())
        };

        BoardView {
            squares,
            turn: state.turn,
            in_check: false,
            outcome: state.outcome,
            captured_by_white: cap_w,
            captured_by_black: cap_b,
            material_balance: mat,
            opening_name: Some("Duck Chess (Ördek Satrancı)".to_string()),
            fen: state.board.to_fen(state.turn, ply),
            status_banner: banner,
            active_protocols: Vec::new(),
            awaiting_duck_placement: state.awaiting_duck,
            protocol_choices: Vec::new(),
            wave_info: None,
        }
    }
}

impl RuleSet for DuckRuleSet {
    fn mode(&self) -> GameMode {
        GameMode::DuckChess
    }

    fn turn(&self) -> Side {
        self.current().turn
    }

    fn outcome(&self) -> GameOutcome {
        self.current().outcome
    }

    fn legal_targets_from(&self, from: Coord) -> Vec<Coord> {
        let cur = self.current();
        if cur.outcome.is_over() || cur.awaiting_duck {
            return Vec::new();
        }
        let Some(p) = cur.board.at(from) else {
            return Vec::new();
        };
        if p.side != cur.turn {
            return Vec::new();
        }
        cur.board.pseudo_targets(from, Self::opts(cur.duck))
    }

    fn needs_promotion(&self, from: Coord, to: Coord) -> bool {
        let cur = self.current();
        !cur.awaiting_duck
            && cur
                .board
                .at(from)
                .is_some_and(|p| p.side == cur.turn && needs_pawn_promo(p, to))
    }

    fn apply_move(
        &mut self,
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
    ) -> Result<PlayedMove, String> {
        let cur = self.current().clone();
        if cur.outcome.is_over() {
            return Err("Oyun bitti".to_string());
        }
        if cur.awaiting_duck {
            // Allow placing duck via `apply_move(to, to, None)` for unified UI click handling!
            self.place_duck(to)?;
            let last = self
                .history
                .last()
                .cloned()
                .unwrap_or_else(|| PlayedMove {
                    ply: 1,
                    san: format!("🦆{to}"),
                    uci: format!("{to}{to}"),
                    from: to,
                    to,
                    captured: None,
                    is_check: false,
                    is_castle: false,
                    is_promotion: false,
                    fen_after: self.current_fen(),
                });
            return Ok(last);
        }

        let piece = cur
            .board
            .at(from)
            .filter(|p| p.side == cur.turn)
            .ok_or_else(|| "Geçerli taş seçilmedi".to_string())?;
        if !cur.board.pseudo_targets(from, Self::opts(cur.duck)).contains(&to) {
            return Err(format!("Geçersiz hamle: {from} -> {to}"));
        }

        let mut next_board = cur.board.clone();
        let captured = next_board.at(to);
        let is_promo = needs_pawn_promo(piece, to);
        let placed = if is_promo {
            Piece::new(piece.side, promotion.unwrap_or(PieceKind::Queen))
        } else {
            piece
        };
        next_board.set(from, None);
        next_board.set(to, Some(placed));

        let king_captured = captured.is_some_and(|c| c.kind == PieceKind::King);
        let next_outcome = if king_captured {
            GameOutcome::Checkmate(cur.turn)
        } else {
            GameOutcome::Ongoing
        };
        let awaiting_duck = !king_captured;
        let next_turn = if king_captured {
            cur.turn.opposite()
        } else {
            cur.turn
        };
        let ply = self.history.len() + 1;
        let played = PlayedMove {
            ply,
            san: format!("{from}-{to}"),
            uci: format!("{from}{to}"),
            from,
            to,
            captured,
            is_check: false,
            is_castle: false,
            is_promotion: is_promo,
            fen_after: next_board.to_fen(next_turn, ply),
        };

        self.states.push(DuckState {
            board: next_board,
            duck: cur.duck,
            turn: next_turn,
            awaiting_duck,
            outcome: next_outcome,
        });
        self.history.push(played.clone());
        Ok(played)
    }

    fn apply_san_or_uci(&mut self, input: &str) -> Result<PlayedMove, String> {
        let cur = self.current();
        if cur.awaiting_duck {
            if let Some(sq) = Coord::from_algebraic(input.trim()) {
                return self.apply_move(sq, sq, None);
            }
        }
        let (from, to, promo) =
            parse_uci_like(input).ok_or_else(|| "Koordinat yazın (örn: e2e4 veya ördek için e5)".to_string())?;
        self.apply_move(from, to, promo)
    }

    fn view_for(&self, _viewer: Side) -> BoardView {
        self.build_view(self.states.len() - 1)
    }

    fn history(&self) -> &[PlayedMove] {
        &self.history
    }

    fn undo(&mut self) -> bool {
        if self.states.len() <= 1 {
            return false;
        }
        let popped = self.states.pop().unwrap();
        if popped.awaiting_duck || popped.outcome.is_over() {
            self.history.pop();
        }
        true
    }

    fn resign(&mut self, loser: Side) {
        if let Some(last) = self.states.last_mut() {
            if !last.outcome.is_over() {
                last.outcome = GameOutcome::Resigned(loser.opposite());
            }
        }
    }

    fn branch_from_ply(&mut self, ply: usize) -> bool {
        if ply >= self.states.len() {
            return false;
        }
        self.states.truncate(ply + 1);
        self.history.truncate(ply.min(self.history.len()));
        true
    }

    fn view_at_ply(&self, ply: usize, _viewer: Side) -> Option<BoardView> {
        if ply >= self.states.len() {
            return None;
        }
        Some(self.build_view(ply))
    }

    fn current_fen(&self) -> String {
        let cur = self.current();
        cur.board.to_fen(cur.turn, self.history.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duck_blocks_sliding_pieces_and_passes_turn_after_placement() {
        let mut game = DuckRuleSet::new();
        game.apply_san_or_uci("e2e4").unwrap();
        assert!(game.is_awaiting_duck());
        assert_eq!(game.turn(), Side::White);

        // Place duck on e5, blocking e7->e5!
        game.place_duck(Coord::from_algebraic("e5").unwrap())
            .unwrap();
        assert!(!game.is_awaiting_duck());
        assert_eq!(game.turn(), Side::Black);

        let e7_targets = game.legal_targets_from(Coord::from_algebraic("e7").unwrap());
        assert!(!e7_targets.contains(&Coord::from_algebraic("e5").unwrap()));
        assert!(e7_targets.contains(&Coord::from_algebraic("e6").unwrap()));
    }
}
