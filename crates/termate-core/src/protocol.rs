use crate::custom_board::{
    compute_custom_captures, needs_pawn_promo, parse_uci_like, CustomBoard, MoveOpts,
};
use crate::ruleset::RuleSet;
use crate::types::{
    Coord, GameMode, GameOutcome, Piece, PieceKind, PlayedMove, ProtocolCard, Side,
};
use crate::view::{BoardView, SquareView, TileEffect, Visibility};
use rand::seq::SliceRandom;

#[derive(Clone)]
struct ProtocolState {
    board: CustomBoard,
    frozen: [u8; 64],
    turn: Side,
    wave: u8,
    max_waves: u8,
    shield_available: bool,
    overclock_bonus_left: bool,
    undo_charges: u8,
    active_cards: Vec<ProtocolCard>,
    pending_choices: Vec<ProtocolCard>,
    outcome: GameOutcome,
}

/// Roguelike "Protocol Run": escalate through 5 waves drafting rule-breaking Protocol cards.
pub struct ProtocolRuleSet {
    start_board: CustomBoard,
    states: Vec<ProtocolState>,
    history: Vec<PlayedMove>,
}

impl Default for ProtocolRuleSet {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtocolRuleSet {
    pub fn new() -> Self {
        let board = build_wave_board(1, &[]);
        Self {
            start_board: board.clone(),
            states: vec![ProtocolState {
                board,
                frozen: [0; 64],
                turn: Side::White,
                wave: 1,
                max_waves: 5,
                shield_available: false,
                overclock_bonus_left: false,
                undo_charges: 1,
                active_cards: Vec::new(),
                pending_choices: Vec::new(),
                outcome: GameOutcome::Ongoing,
            }],
            history: Vec::new(),
        }
    }

    fn current(&self) -> &ProtocolState {
        self.states.last().expect("ProtocolRun always has state")
    }

    fn opts_for(state: &ProtocolState) -> MoveOpts {
        let phantom = state.active_cards.contains(&ProtocolCard::PhantomPawn);
        let sniper = state.active_cards.contains(&ProtocolCard::SniperBishop);
        MoveOpts {
            duck: None,
            allow_king_capture: true,
            phantom_pawn_side: if phantom { Some(Side::White) } else { None },
            sniper_bishop_side: if sniper { Some(Side::White) } else { None },
        }
    }

    fn roll_choices(active: &[ProtocolCard]) -> Vec<ProtocolCard> {
        let mut pool: Vec<ProtocolCard> = ProtocolCard::all()
            .into_iter()
            .filter(|c| {
                matches!(
                    c,
                    ProtocolCard::ReinforceKnight
                        | ProtocolCard::ReinforceBishop
                        | ProtocolCard::ReinforceRook
                        | ProtocolCard::RewindCharge
                ) || !active.contains(c)
            })
            .collect();
        pool.shuffle(&mut rand::thread_rng());
        pool.into_iter().take(3).collect()
    }
}

fn build_wave_board(wave: u8, active_cards: &[ProtocolCard]) -> CustomBoard {
    let mut b = CustomBoard::empty();

    // Player (White) army starts lean and scales with Reinforce cards + wave survival
    b.set(
        Coord::from_algebraic("e1").unwrap(),
        Some(Piece::new(Side::White, PieceKind::King)),
    );
    b.set(
        Coord::from_algebraic("g1").unwrap(),
        Some(Piece::new(Side::White, PieceKind::Knight)),
    );
    b.set(
        Coord::from_algebraic("d2").unwrap(),
        Some(Piece::new(Side::White, PieceKind::Pawn)),
    );
    b.set(
        Coord::from_algebraic("e2").unwrap(),
        Some(Piece::new(Side::White, PieceKind::Pawn)),
    );
    b.set(
        Coord::from_algebraic("f2").unwrap(),
        Some(Piece::new(Side::White, PieceKind::Pawn)),
    );

    let mut extra_slots = [
        Coord::from_algebraic("b1").unwrap(),
        Coord::from_algebraic("c1").unwrap(),
        Coord::from_algebraic("f1").unwrap(),
        Coord::from_algebraic("a1").unwrap(),
        Coord::from_algebraic("h1").unwrap(),
        Coord::from_algebraic("d1").unwrap(),
    ]
    .into_iter();

    for card in active_cards {
        let kind = match card {
            ProtocolCard::ReinforceKnight => Some(PieceKind::Knight),
            ProtocolCard::ReinforceBishop => Some(PieceKind::Bishop),
            ProtocolCard::ReinforceRook => Some(PieceKind::Rook),
            _ => None,
        };
        if let Some(k) = kind {
            if let Some(sq) = extra_slots.next() {
                b.set(sq, Some(Piece::new(Side::White, k)));
            }
        }
    }

    // Enemy (Black) wave army escalates each floor
    b.set(
        Coord::from_algebraic("e8").unwrap(),
        Some(Piece::new(Side::Black, PieceKind::King)),
    );
    match wave {
        1 => {
            for sq in ["d7", "e7", "f7"] {
                b.set(
                    Coord::from_algebraic(sq).unwrap(),
                    Some(Piece::new(Side::Black, PieceKind::Pawn)),
                );
            }
            b.set(
                Coord::from_algebraic("c8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Knight)),
            );
        }
        2 => {
            for sq in ["c7", "d7", "e7", "f7"] {
                b.set(
                    Coord::from_algebraic(sq).unwrap(),
                    Some(Piece::new(Side::Black, PieceKind::Pawn)),
                );
            }
            b.set(
                Coord::from_algebraic("b8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Knight)),
            );
            b.set(
                Coord::from_algebraic("f8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Bishop)),
            );
        }
        3 => {
            for sq in ["b7", "c7", "d7", "e7", "f7"] {
                b.set(
                    Coord::from_algebraic(sq).unwrap(),
                    Some(Piece::new(Side::Black, PieceKind::Pawn)),
                );
            }
            b.set(
                Coord::from_algebraic("a8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Rook)),
            );
            b.set(
                Coord::from_algebraic("g8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Knight)),
            );
        }
        4 => {
            for sq in ["b7", "c7", "d7", "e7", "f7", "g7"] {
                b.set(
                    Coord::from_algebraic(sq).unwrap(),
                    Some(Piece::new(Side::Black, PieceKind::Pawn)),
                );
            }
            b.set(
                Coord::from_algebraic("a8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Rook)),
            );
            b.set(
                Coord::from_algebraic("c8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Bishop)),
            );
            b.set(
                Coord::from_algebraic("g8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Knight)),
            );
        }
        _ => {
            // Wave 5 Boss Floor
            for sq in ["a7", "b7", "c7", "d7", "e7", "f7", "g7", "h7"] {
                b.set(
                    Coord::from_algebraic(sq).unwrap(),
                    Some(Piece::new(Side::Black, PieceKind::Pawn)),
                );
            }
            b.set(
                Coord::from_algebraic("d8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Queen)),
            );
            b.set(
                Coord::from_algebraic("a8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Rook)),
            );
            b.set(
                Coord::from_algebraic("g8").unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Knight)),
            );
        }
    }

    b
}

impl RuleSet for ProtocolRuleSet {
    fn mode(&self) -> GameMode {
        GameMode::ProtocolRun
    }

    fn turn(&self) -> Side {
        self.current().turn
    }

    fn outcome(&self) -> GameOutcome {
        self.current().outcome
    }

    fn choose_protocol(&mut self, idx: usize) -> Result<String, String> {
        let cur = self.current().clone();
        let Some(&card) = cur.pending_choices.get(idx) else {
            return Err("Geçersiz protokol kartı".to_string());
        };
        let mut active = cur.active_cards.clone();
        active.push(card);

        let next_wave = cur.wave + 1;
        let next_board = build_wave_board(next_wave, &active);
        let undo_charges = cur.undo_charges
            + if card == ProtocolCard::RewindCharge {
                1
            } else {
                0
            };
        let shield_available = active.contains(&ProtocolCard::ShieldedKing);
        let overclock = active.contains(&ProtocolCard::Overclock);

        self.start_board = next_board.clone();
        self.states.push(ProtocolState {
            board: next_board,
            frozen: [0; 64],
            turn: Side::White,
            wave: next_wave,
            max_waves: cur.max_waves,
            shield_available,
            overclock_bonus_left: overclock,
            undo_charges,
            active_cards: active,
            pending_choices: Vec::new(),
            outcome: GameOutcome::Ongoing,
        });

        Ok(format!("Protokol yüklendi: {} (Kat {next_wave}/5)", card.title()))
    }

    fn legal_targets_from(&self, from: Coord) -> Vec<Coord> {
        let cur = self.current();
        if cur.outcome.is_over() || !cur.pending_choices.is_empty() {
            return Vec::new();
        }
        if cur.frozen[from.to_index()] > 0 {
            return Vec::new();
        }
        let Some(p) = cur.board.at(from) else {
            return Vec::new();
        };
        if p.side != cur.turn {
            return Vec::new();
        }
        cur.board.pseudo_targets(from, Self::opts_for(cur))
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
            return Err("Run bitti".to_string());
        }
        if !cur.pending_choices.is_empty() {
            return Err("Önce bir Protokol kartı seç (1/2/3)".to_string());
        }
        if cur.frozen[from.to_index()] > 0 {
            return Err("Bu taş EMP ile dondurulmuş!".to_string());
        }
        let piece = cur
            .board
            .at(from)
            .filter(|p| p.side == cur.turn)
            .ok_or_else(|| "Geçerli taş seçilmedi".to_string())?;
        let opts = Self::opts_for(&cur);
        if !cur.board.pseudo_targets(from, opts).contains(&to) {
            return Err(format!("Geçersiz hamle: {from} -> {to}"));
        }

        let mut next_board = cur.board.clone();
        let mut next_frozen = cur.frozen;
        let captured = next_board.at(to);
        let mut next_shield = cur.shield_available;

        // Aegis Shield blocks 1 lethal attack on White's King per wave!
        let mut blocked_by_shield = false;
        if captured.is_some_and(|c| c.side == Side::White && c.kind == PieceKind::King)
            && next_shield
        {
            next_shield = false;
            blocked_by_shield = true;
        }

        let is_promo = needs_pawn_promo(piece, to);
        let placed = if is_promo {
            Piece::new(piece.side, promotion.unwrap_or(PieceKind::Queen))
        } else {
            piece
        };

        if !blocked_by_shield {
            next_board.set(from, None);
            next_frozen[from.to_index()] = 0;
            next_board.set(to, Some(placed));
            next_frozen[to.to_index()] = 0;
        } else {
            // Attacker bounces/is destroyed by Aegis Shield!
            next_board.set(from, None);
        }

        // EMP Lock card: White capture freezes nearest Black non-king piece for 2 turns
        if cur.turn == Side::White
            && captured.is_some()
            && cur.active_cards.contains(&ProtocolCard::EmpLock)
        {
            if let Some(target_idx) = (0..64)
                .filter(|&i| {
                    next_board.cells[i]
                        .is_some_and(|p| p.side == Side::Black && p.kind != PieceKind::King)
                })
                .min_by_key(|&i| {
                    let c = Coord::from_index(i).unwrap();
                    (c.file as i32 - to.file as i32).abs()
                        + (c.rank as i32 - to.rank as i32).abs()
                })
            {
                next_frozen[target_idx] = 2;
            }
        }

        // Decrement frozen counters on the side that just finished moving
        for (idx, cell) in next_board.cells.iter().enumerate() {
            if cell.is_some_and(|p| p.side == cur.turn) && next_frozen[idx] > 0 {
                next_frozen[idx] -= 1;
            }
        }

        let enemy_king_captured =
            captured.is_some_and(|c| c.side == Side::Black && c.kind == PieceKind::King);
        let player_king_captured = !blocked_by_shield
            && captured.is_some_and(|c| c.side == Side::White && c.kind == PieceKind::King);

        let (next_outcome, pending_choices) = if enemy_king_captured {
            if cur.wave >= cur.max_waves {
                (GameOutcome::Checkmate(Side::White), Vec::new())
            } else {
                (GameOutcome::Ongoing, Self::roll_choices(&cur.active_cards))
            }
        } else if player_king_captured {
            (GameOutcome::Checkmate(Side::Black), Vec::new())
        } else {
            (GameOutcome::Ongoing, Vec::new())
        };

        // Overclock card grants Knights 1 bonus move per White turn
        let use_overclock = cur.turn == Side::White
            && piece.kind == PieceKind::Knight
            && cur.overclock_bonus_left
            && pending_choices.is_empty()
            && !next_outcome.is_over();

        let (next_turn, next_overclock) = if use_overclock {
            (Side::White, false)
        } else {
            let next_t = cur.turn.opposite();
            let refill = next_t == Side::White && cur.active_cards.contains(&ProtocolCard::Overclock);
            (next_t, refill)
        };

        let ply = self.history.len() + 1;
        let san = if blocked_by_shield {
            format!("🛡AEGIS!({from})")
        } else if captured.is_some() {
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
            fen_after: next_board.to_fen(next_turn, ply),
        };

        self.states.push(ProtocolState {
            board: next_board,
            frozen: next_frozen,
            turn: next_turn,
            wave: cur.wave,
            max_waves: cur.max_waves,
            shield_available: next_shield,
            overclock_bonus_left: next_overclock,
            undo_charges: cur.undo_charges,
            active_cards: cur.active_cards,
            pending_choices,
            outcome: next_outcome,
        });
        self.history.push(played.clone());
        Ok(played)
    }

    fn apply_san_or_uci(&mut self, input: &str) -> Result<PlayedMove, String> {
        let (from, to, promo) =
            parse_uci_like(input).ok_or_else(|| "Koordinat yazın (örn: g1f3)".to_string())?;
        self.apply_move(from, to, promo)
    }

    fn view_for(&self, _viewer: Side) -> BoardView {
        let state = self.current();
        let last_move = self.history.last();
        let opts = Self::opts_for(state);

        let mut squares = Vec::with_capacity(64);
        for idx in 0..64 {
            let coord = Coord::from_index(idx).unwrap();
            let piece = state.board.cells[idx];
            let w_att = state.board.attackers_at(coord, Side::White, opts);
            let b_att = state.board.attackers_at(coord, Side::Black, opts);
            let mut effects = Vec::new();
            if state.frozen[idx] > 0 {
                effects.push(TileEffect::Frozen(state.frozen[idx]));
            }
            if state.shield_available
                && piece.is_some_and(|p| p.side == Side::White && p.kind == PieceKind::King)
            {
                effects.push(TileEffect::Shielded);
            }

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
                effects,
                has_duck: false,
                cooldown_pct: None,
                is_blast_zone: false,
            });
        }

        let (cap_w, cap_b, mat) = compute_custom_captures(&self.start_board, &state.board);
        BoardView {
            squares,
            turn: state.turn,
            in_check: false,
            outcome: state.outcome,
            captured_by_white: cap_w,
            captured_by_black: cap_b,
            material_balance: mat,
            opening_name: Some(format!(
                "Protocol Run • Kat {}/{}",
                state.wave, state.max_waves
            )),
            fen: self.current_fen(),
            status_banner: Some(format!(
                "Kat {}/{} • Rewind Hakkı: {} • Şahı ele geçir!",
                state.wave, state.max_waves, state.undo_charges
            )),
            active_protocols: state
                .active_cards
                .iter()
                .map(|c| c.title().to_string())
                .collect(),
            awaiting_duck_placement: false,
            protocol_choices: state.pending_choices.clone(),
            wave_info: Some((state.wave, state.max_waves)),
        }
    }

    fn history(&self) -> &[PlayedMove] {
        &self.history
    }

    fn undo(&mut self) -> bool {
        if self.states.len() <= 1 || self.current().undo_charges == 0 {
            return false;
        }
        let charges = self.current().undo_charges - 1;
        self.states.pop();
        self.history.pop();
        if let Some(last) = self.states.last_mut() {
            last.undo_charges = charges;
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

    fn branch_from_ply(&mut self, _ply: usize) -> bool {
        false
    }

    fn view_at_ply(&self, _ply: usize, viewer: Side) -> Option<BoardView> {
        Some(self.view_for(viewer))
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
    fn protocol_run_wave_clear_triggers_3_card_draft_and_advances_to_wave_2() {
        let mut game = ProtocolRuleSet::new();
        game.apply_san_or_uci("g1f3").unwrap();
        game.apply_san_or_uci("c8b6").unwrap();
        game.apply_san_or_uci("f3g5").unwrap();
        game.apply_san_or_uci("b6c8").unwrap();
        game.apply_san_or_uci("g5e6").unwrap();
        game.apply_san_or_uci("c8b6").unwrap();
        game.apply_san_or_uci("e6g7").unwrap();
        game.apply_san_or_uci("b6c8").unwrap();
        game.apply_san_or_uci("g7e8").unwrap();

        let view = game.view_for(Side::White);
        assert_eq!(view.protocol_choices.len(), 3);
        let msg = game.choose_protocol(0).unwrap();
        assert!(msg.contains("Kat 2/5"));
        assert_eq!(game.view_for(Side::White).wave_info, Some((2, 5)));
    }
}
