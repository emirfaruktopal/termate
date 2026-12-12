use crate::custom_board::{
    compute_custom_captures, needs_pawn_promo, parse_uci_like, CustomBoard, MoveOpts,
};
use crate::ruleset::RuleSet;
use crate::types::{Coord, GameMode, GameOutcome, Piece, PieceKind, PlayedMove, Side};
use crate::view::{BoardView, SquareView, Visibility};

#[derive(Clone)]
struct EclipseState {
    board: CustomBoard,
    turn: Side,
    outcome: GameOutcome,
}

/// Fog-of-War Chess with Radar Ping boundary sensing and Regicide victory.
pub struct EclipseRuleSet {
    start_board: CustomBoard,
    states: Vec<EclipseState>,
    history: Vec<PlayedMove>,
}

impl Default for EclipseRuleSet {
    fn default() -> Self {
        Self::new()
    }
}

impl EclipseRuleSet {
    pub fn new() -> Self {
        let start = CustomBoard::standard_initial();
        Self {
            start_board: start.clone(),
            states: vec![EclipseState {
                board: start,
                turn: Side::White,
                outcome: GameOutcome::Ongoing,
            }],
            history: Vec::new(),
        }
    }

    fn current(&self) -> &EclipseState {
        self.states.last().expect("Eclipse always has initial state")
    }

    fn opts() -> MoveOpts {
        MoveOpts {
            duck: None,
            allow_king_capture: true,
            phantom_pawn_side: None,
            sniper_bishop_side: None,
        }
    }

    fn build_view(&self, ply: usize, viewer: Side) -> BoardView {
        let state = &self.states[ply];
        let last_move = if ply > 0 {
            self.history.get(ply - 1)
        } else {
            None
        };

        // Compute visible squares for `viewer` (occupied by viewer + reachable targets)
        let mut visible = [false; 64];
        for idx in 0..64 {
            let coord = Coord::from_index(idx).unwrap();
            if state.board.cells[idx].is_some_and(|p| p.side == viewer) {
                visible[idx] = true;
                for target in state.board.pseudo_targets(coord, Self::opts()) {
                    visible[target.to_index()] = true;
                }
                // Pawn diagonal attack squares also give forward vision
                if let Some(p) = state.board.cells[idx] {
                    if p.kind == PieceKind::Pawn {
                        let dir = if viewer == Side::White { 1i8 } else { -1 };
                        for df in [-1i8, 1] {
                            let nf = coord.file as i8 + df;
                            let nr = coord.rank as i8 + dir;
                            if (0..8).contains(&nf) && (0..8).contains(&nr) {
                                let diag = Coord::new(nf as u8, nr as u8).unwrap();
                                visible[diag.to_index()] = true;
                            }
                        }
                    }
                }
            }
        }

        // If game is over, reveal the entire board!
        let reveal_all = state.outcome.is_over();

        let mut squares = Vec::with_capacity(64);
        for idx in 0..64 {
            let coord = Coord::from_index(idx).unwrap();
            let raw_piece = state.board.cells[idx];
            let is_vis = reveal_all || visible[idx];

            let visibility = if is_vis {
                Visibility::Visible
            } else if raw_piece.is_some_and(|p| p.side != viewer)
                && has_adjacent_visible(&visible, coord)
            {
                Visibility::RadarPing
            } else {
                Visibility::Fog
            };

            let piece = if visibility == Visibility::Visible {
                raw_piece
            } else {
                None
            };

            let w_att = if visibility == Visibility::Visible {
                state.board.attackers_at(coord, Side::White, Self::opts())
            } else {
                0
            };
            let b_att = if visibility == Visibility::Visible {
                state.board.attackers_at(coord, Side::Black, Self::opts())
            } else {
                0
            };

            let is_last_from = visibility == Visibility::Visible
                && last_move.is_some_and(|m| m.from == coord);
            let is_last_to = visibility == Visibility::Visible
                && last_move.is_some_and(|m| m.to == coord);

            squares.push(SquareView {
                coord,
                piece,
                visibility,
                white_attackers: w_att,
                black_attackers: b_att,
                heat: w_att as i8 - b_att as i8,
                is_last_from,
                is_last_to,
                is_check_king: false,
                effects: Vec::new(),
                has_duck: false,
                cooldown_pct: None,
                is_blast_zone: false,
            });
        }

        // Captured pieces and material are part of the hidden state until the game ends.
        let (cap_w, cap_b, mat) = if reveal_all {
            compute_custom_captures(&self.start_board, &state.board)
        } else {
            (Vec::new(), Vec::new(), 0)
        };
        BoardView {
            squares,
            turn: state.turn,
            in_check: false,
            outcome: state.outcome,
            captured_by_white: cap_w,
            captured_by_black: cap_b,
            material_balance: mat,
            opening_name: Some("Eclipse: Şahı Avla (~ Radar Ping)".to_string()),
            fen: state.board.to_fen(state.turn, ply),
            status_banner: Some("Görüş dışındaki düşmanlar '~' radar paraziti verir".to_string()),
            active_protocols: Vec::new(),
            awaiting_duck_placement: false,
            protocol_choices: Vec::new(),
            wave_info: None,
        }
    }
}

fn has_adjacent_visible(visible: &[bool; 64], c: Coord) -> bool {
    for df in -1i8..=1 {
        for dr in -1i8..=1 {
            if df == 0 && dr == 0 {
                continue;
            }
            let nf = c.file as i8 + df;
            let nr = c.rank as i8 + dr;
            if (0..8).contains(&nf) && (0..8).contains(&nr) {
                let adj = Coord::new(nf as u8, nr as u8).unwrap();
                if visible[adj.to_index()] {
                    return true;
                }
            }
        }
    }
    false
}

impl RuleSet for EclipseRuleSet {
    fn mode(&self) -> GameMode {
        GameMode::EclipseFog
    }

    fn turn(&self) -> Side {
        self.current().turn
    }

    fn outcome(&self) -> GameOutcome {
        self.current().outcome
    }

    fn legal_targets_from(&self, from: Coord) -> Vec<Coord> {
        let cur = self.current();
        if cur.outcome.is_over() {
            return Vec::new();
        }
        let Some(p) = cur.board.at(from) else {
            return Vec::new();
        };
        if p.side != cur.turn {
            return Vec::new();
        }
        cur.board.pseudo_targets(from, Self::opts())
    }

    fn needs_promotion(&self, from: Coord, to: Coord) -> bool {
        let cur = self.current();
        cur.board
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
        let piece = cur
            .board
            .at(from)
            .filter(|p| p.side == cur.turn)
            .ok_or_else(|| "Geçerli taş seçilmedi".to_string())?;
        let targets = cur.board.pseudo_targets(from, Self::opts());
        if !targets.contains(&to) {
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

        let next_outcome = if captured.is_some_and(|c| c.kind == PieceKind::King) {
            GameOutcome::Checkmate(cur.turn)
        } else {
            GameOutcome::Ongoing
        };
        let next_turn = cur.turn.opposite();
        let ply = self.history.len() + 1;
        let fen_after = next_board.to_fen(next_turn, ply);
        let san = if captured.is_some() {
            format!("{from}x{to}")
        } else {
            format!("{from}-{to}")
        };
        let uci = format!("{from}{to}");
        let played = PlayedMove {
            ply,
            san,
            uci,
            from,
            to,
            captured,
            is_check: false,
            is_castle: false,
            is_promotion: is_promo,
            fen_after,
        };

        self.states.push(EclipseState {
            board: next_board,
            turn: next_turn,
            outcome: next_outcome,
        });
        self.history.push(played.clone());
        Ok(played)
    }

    fn apply_san_or_uci(&mut self, input: &str) -> Result<PlayedMove, String> {
        let (from, to, promo) =
            parse_uci_like(input).ok_or_else(|| "Koordinat yazın (örn: e2e4)".to_string())?;
        self.apply_move(from, to, promo)
    }

    fn view_for(&self, viewer: Side) -> BoardView {
        self.build_view(self.states.len() - 1, viewer)
    }

    fn history(&self) -> &[PlayedMove] {
        &self.history
    }

    fn undo(&mut self) -> bool {
        if self.history.is_empty() {
            return false;
        }
        self.history.pop();
        self.states.pop();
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
        self.history.truncate(ply);
        true
    }

    fn view_at_ply(&self, ply: usize, viewer: Side) -> Option<BoardView> {
        if ply >= self.states.len() {
            return None;
        }
        Some(self.build_view(ply, viewer))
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
    fn fog_hides_distant_enemy_and_radar_pings_adjacent_enemy() {
        let mut game = EclipseRuleSet::new();
        // Advance white pawn e2->e4, then black e7->e5: from e4, e5 is directly in front? No, pawns don't see straight ahead as capture,
        // wait: White e4 sees e5? Pawns in pseudo_targets can't move to occupied e5, so e5 is NOT visible to e4 pawn!
        // Instead e5 IS 1 step away from visible e4 (and d5/f5 if white knight/queen sees them) -> e5 becomes RadarPing!
        game.apply_move(
            Coord::from_algebraic("e2").unwrap(),
            Coord::from_algebraic("e4").unwrap(),
            None,
        )
        .unwrap();
        game.apply_move(
            Coord::from_algebraic("e7").unwrap(),
            Coord::from_algebraic("e5").unwrap(),
            None,
        )
        .unwrap();

        let view = game.view_for(Side::White);
        let e5 = view.at(Coord::from_algebraic("e5").unwrap());
        assert_eq!(e5.visibility, Visibility::RadarPing);
        assert!(e5.piece.is_none());

        let a8 = view.at(Coord::from_algebraic("a8").unwrap());
        assert_eq!(a8.visibility, Visibility::Fog);
        assert!(a8.piece.is_none());
    }

    #[test]
    fn fog_hides_captures_and_material_until_game_over() {
        let mut game = EclipseRuleSet::new();
        for (from, to) in [("e2", "e4"), ("d7", "d5"), ("e4", "d5")] {
            game.apply_move(
                Coord::from_algebraic(from).unwrap(),
                Coord::from_algebraic(to).unwrap(),
                None,
            )
            .unwrap();
        }

        let view = game.view_for(Side::White);
        assert!(view.captured_by_white.is_empty());
        assert!(view.captured_by_black.is_empty());
        assert_eq!(view.material_balance, 0);
    }
}
