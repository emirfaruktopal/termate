use crate::openings::detect_opening;
use crate::ruleset::RuleSet;
use crate::types::{Coord, GameMode, GameOutcome, Piece, PieceKind, PlayedMove, Side};
use crate::view::{BoardView, SquareView, Visibility};
use rand::Rng;
use shakmaty::fen::Fen;
use shakmaty::san::{San, SanPlus};
use shakmaty::uci::UciMove;
use shakmaty::{
    Bitboard, Board, CastlingMode, Chess, Color, EnPassantMode, File, FromSetup, Move, Outcome,
    Position, Rank, Role, Setup, Square,
};
use std::num::NonZeroU32;

/// Standard & Chess960 implementation of `RuleSet` backed by `shakmaty`.
pub struct StandardRuleSet {
    mode: GameMode,
    castling_mode: CastlingMode,
    positions: Vec<Chess>,
    history: Vec<PlayedMove>,
    forced_outcome: Option<GameOutcome>,
}

impl StandardRuleSet {
    /// Starts a standard chess game.
    pub fn new_classic() -> Self {
        Self {
            mode: GameMode::Classic,
            castling_mode: CastlingMode::Standard,
            positions: vec![Chess::default()],
            history: Vec::new(),
            forced_outcome: None,
        }
    }

    /// Starts a Chess960 game using a Scharnagl index (0..960) or a random one if `None`.
    pub fn new_chess960(seed: Option<u64>) -> Self {
        let index = match seed {
            Some(s) => (s % 960) as usize,
            None => rand::thread_rng().gen_range(0..960),
        };
        let pos = build_chess960_position(index);
        Self {
            mode: GameMode::Chess960,
            castling_mode: CastlingMode::Chess960,
            positions: vec![pos],
            history: Vec::new(),
            forced_outcome: None,
        }
    }

    /// Creates a `StandardRuleSet` from an existing FEN string (useful for tests/analysis).
    pub fn from_fen(fen_str: &str, mode: GameMode) -> Result<Self, String> {
        let fen: Fen = fen_str
            .parse()
            .map_err(|e| format!("Invalid FEN '{fen_str}': {e}"))?;
        let castling_mode = match mode {
            GameMode::Chess960 => CastlingMode::Chess960,
            _ => CastlingMode::Standard,
        };
        let pos: Chess = fen
            .into_position(castling_mode)
            .map_err(|e| format!("Illegal position: {e}"))?;
        Ok(Self {
            mode,
            castling_mode,
            positions: vec![pos],
            history: Vec::new(),
            forced_outcome: None,
        })
    }

    fn current_pos(&self) -> &Chess {
        self.positions
            .last()
            .expect("StandardRuleSet always maintains at least the initial position")
    }

    fn compute_outcome_at(&self, ply: usize) -> GameOutcome {
        if let Some(forced) = self.forced_outcome {
            if ply + 1 == self.positions.len() {
                return forced;
            }
        }

        let pos = &self.positions[ply];
        if let Some(outcome) = pos.outcome() {
            return match outcome {
                Outcome::Decisive { winner } => {
                    GameOutcome::Checkmate(Side::from_shakmaty(winner))
                }
                Outcome::Draw => {
                    if pos.is_stalemate() {
                        GameOutcome::Stalemate
                    } else {
                        GameOutcome::DrawInsufficientMaterial
                    }
                }
            };
        }

        if pos.halfmoves() >= 100 {
            return GameOutcome::DrawFiftyMove;
        }

        // Threefold repetition check using board + turn + castling + en-passant key.
        let target_key = repetition_key(pos);
        let count = self.positions[..=ply]
            .iter()
            .filter(|p| repetition_key(p) == target_key)
            .count();
        if count >= 3 {
            return GameOutcome::DrawRepetition;
        }

        GameOutcome::Ongoing
    }

    fn build_view_at(&self, ply: usize) -> BoardView {
        let pos = &self.positions[ply];
        let board = pos.board();
        let occupied = board.occupied();
        let in_check = pos.is_check();
        let turn_color = pos.turn();
        let last_move = if ply > 0 {
            self.history.get(ply - 1)
        } else {
            None
        };

        let mut squares = Vec::with_capacity(64);
        for idx in 0..64 {
            let coord = Coord::from_index(idx).expect("0..64");
            let sq = coord.to_shakmaty();
            let piece = board.piece_at(sq).map(|p| Piece {
                side: Side::from_shakmaty(p.color),
                kind: PieceKind::from_shakmaty(p.role),
            });

            let white_attackers = board.attacks_to(sq, Color::White, occupied).count() as u8;
            let black_attackers = board.attacks_to(sq, Color::Black, occupied).count() as u8;
            let heat = white_attackers as i8 - black_attackers as i8;

            let is_last_from = last_move.is_some_and(|m| m.from == coord);
            let is_last_to = last_move.is_some_and(|m| m.to == coord);
            let is_check_king = in_check
                && piece.is_some_and(|p| {
                    p.kind == PieceKind::King && p.side == Side::from_shakmaty(turn_color)
                });

            squares.push(SquareView {
                coord,
                piece,
                visibility: Visibility::Visible,
                white_attackers,
                black_attackers,
                heat,
                is_last_from,
                is_last_to,
                is_check_king,
                effects: Vec::new(),
                has_duck: false,
                cooldown_pct: None,
                is_blast_zone: false,
            });
        }

        let (captured_by_white, captured_by_black, material_balance) =
            compute_captures_and_material(&self.positions[0], pos);

        let opening_name = detect_opening(&self.history[..ply]).map(str::to_string);
        let fen = Fen::from_position(pos.clone(), EnPassantMode::Legal).to_string();

        BoardView {
            squares,
            turn: Side::from_shakmaty(turn_color),
            in_check,
            outcome: self.compute_outcome_at(ply),
            captured_by_white,
            captured_by_black,
            material_balance,
            opening_name,
            fen,
            status_banner: None,
            active_protocols: Vec::new(),
            awaiting_duck_placement: false,
            protocol_choices: Vec::new(),
            wave_info: None,
        }
    }

    fn execute_shakmaty_move(&mut self, mv: Move) -> Result<PlayedMove, String> {
        if self.outcome().is_over() {
            return Err("Game is already over".to_string());
        }

        let pos = self.current_pos().clone();
        let san = SanPlus::from_move(pos.clone(), &mv).to_string();
        let uci = UciMove::from_move(&mv, self.castling_mode).to_string();

        let from = mv
            .from()
            .map(Coord::from_shakmaty)
            .ok_or_else(|| "Unsupported drop move".to_string())?;
        let to = move_ui_target(&mv, self.mode);

        let captured = mv.capture().map(|role| Piece {
            side: Side::from_shakmaty(pos.turn().other()),
            kind: PieceKind::from_shakmaty(role),
        });
        let is_castle = mv.is_castle();
        let is_promotion = mv.promotion().is_some();

        let next_pos = pos
            .play(&mv)
            .map_err(|e| format!("Illegal move: {e}"))?;
        let is_check = next_pos.is_check();
        let fen_after = Fen::from_position(next_pos.clone(), EnPassantMode::Legal).to_string();

        let played = PlayedMove {
            ply: self.history.len() + 1,
            san: san.trim_end_matches(['+', '#']).to_string(),
            uci,
            from,
            to,
            captured,
            is_check,
            is_castle,
            is_promotion,
            fen_after,
        };

        self.positions.push(next_pos);
        self.history.push(played.clone());
        Ok(played)
    }
}

impl RuleSet for StandardRuleSet {
    fn mode(&self) -> GameMode {
        self.mode
    }

    fn turn(&self) -> Side {
        Side::from_shakmaty(self.current_pos().turn())
    }

    fn outcome(&self) -> GameOutcome {
        self.compute_outcome_at(self.positions.len() - 1)
    }

    fn legal_targets_from(&self, from: Coord) -> Vec<Coord> {
        if self.outcome().is_over() {
            return Vec::new();
        }
        let from_sq = from.to_shakmaty();
        let mut targets = Vec::new();
        for mv in self.current_pos().legal_moves() {
            if mv.from() == Some(from_sq) {
                let target = move_ui_target(&mv, self.mode);
                if !targets.contains(&target) {
                    targets.push(target);
                }
            }
        }
        targets
    }

    fn needs_promotion(&self, from: Coord, to: Coord) -> bool {
        if self.outcome().is_over() {
            return false;
        }
        let from_sq = from.to_shakmaty();
        let to_sq = to.to_shakmaty();
        self.current_pos().legal_moves().into_iter().any(|mv| {
            mv.from() == Some(from_sq) && mv.to() == to_sq && mv.promotion().is_some()
        })
    }

    fn apply_move(
        &mut self,
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
    ) -> Result<PlayedMove, String> {
        if self.outcome().is_over() {
            return Err("Game is already over".to_string());
        }
        let from_sq = from.to_shakmaty();
        let to_sq = to.to_shakmaty();
        let promo_role = promotion.map(PieceKind::to_shakmaty);

        let matched = self
            .current_pos()
            .legal_moves()
            .into_iter()
            .find(|mv| match *mv {
                Move::Castle { king, rook } => {
                    king == from_sq
                        && (to_sq == rook
                            || (to_sq == king_castle_dest(king, rook) && to_sq != king))
                }
                _ => {
                    mv.from() == Some(from_sq)
                        && mv.to() == to_sq
                        && match (mv.promotion(), promo_role) {
                            (Some(r), Some(wanted)) => r == wanted,
                            (Some(r), None) => r == Role::Queen,
                            (None, _) => true,
                        }
                }
            })
            .ok_or_else(|| format!("Illegal move from {from} to {to}"))?;

        self.execute_shakmaty_move(matched)
    }

    fn apply_san_or_uci(&mut self, input: &str) -> Result<PlayedMove, String> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err("Empty move".to_string());
        }
        let pos = self.current_pos();

        if let Ok(san) = trimmed.parse::<San>() {
            if let Ok(mv) = san.to_move(pos) {
                return self.execute_shakmaty_move(mv);
            }
        }

        if let Ok(uci) = trimmed.parse::<UciMove>() {
            if let Ok(mv) = uci.to_move(pos) {
                return self.execute_shakmaty_move(mv);
            }
        }

        Err(format!("Invalid or illegal move: '{trimmed}'"))
    }

    fn view_for(&self, _viewer: Side) -> BoardView {
        self.build_view_at(self.positions.len() - 1)
    }

    fn history(&self) -> &[PlayedMove] {
        &self.history
    }

    fn undo(&mut self) -> bool {
        if self.history.is_empty() {
            return false;
        }
        self.forced_outcome = None;
        self.history.pop();
        self.positions.pop();
        true
    }

    fn resign(&mut self, loser: Side) {
        if !self.outcome().is_over() {
            self.forced_outcome = Some(GameOutcome::Resigned(loser.opposite()));
        }
    }

    fn branch_from_ply(&mut self, ply: usize) -> bool {
        if ply >= self.positions.len() {
            return false;
        }
        self.forced_outcome = None;
        self.positions.truncate(ply + 1);
        self.history.truncate(ply);
        true
    }

    fn view_at_ply(&self, ply: usize, _viewer: Side) -> Option<BoardView> {
        if ply >= self.positions.len() {
            return None;
        }
        Some(self.build_view_at(ply))
    }

    fn current_fen(&self) -> String {
        Fen::from_position(self.current_pos().clone(), EnPassantMode::Legal).to_string()
    }
}

/// Maps castling king destination square (`g1`/`c1`/`g8`/`c8`).
pub fn king_castle_dest(king: Square, rook: Square) -> Square {
    let file = if rook.file() > king.file() {
        File::G
    } else {
        File::C
    };
    Square::from_coords(file, king.rank())
}

fn move_ui_target(mv: &Move, mode: GameMode) -> Coord {
    match *mv {
        Move::Castle { king, rook } => match mode {
            GameMode::Chess960 => Coord::from_shakmaty(rook),
            _ => Coord::from_shakmaty(king_castle_dest(king, rook)),
        },
        _ => Coord::from_shakmaty(mv.to()),
    }
}

fn repetition_key(pos: &Chess) -> (Board, Color, Bitboard, Option<Square>) {
    (
        pos.board().clone(),
        pos.turn(),
        pos.castles().castling_rights(),
        pos.ep_square(EnPassantMode::Legal),
    )
}

fn compute_captures_and_material(
    start: &Chess,
    current: &Chess,
) -> (Vec<PieceKind>, Vec<PieceKind>, i32) {
    let roles = [
        PieceKind::Queen,
        PieceKind::Rook,
        PieceKind::Bishop,
        PieceKind::Knight,
        PieceKind::Pawn,
    ];

    let mut cap_white = Vec::new();
    let mut cap_black = Vec::new();
    let mut white_mat = 0i32;
    let mut black_mat = 0i32;

    for kind in roles {
        let role = kind.to_shakmaty();
        let w_now = current.board().by_color(Color::White) & current.board().by_role(role);
        let b_now = current.board().by_color(Color::Black) & current.board().by_role(role);
        white_mat += (w_now.count() as i32) * kind.value_cp();
        black_mat += (b_now.count() as i32) * kind.value_cp();

        let w_start = (start.board().by_color(Color::White) & start.board().by_role(role)).count();
        let b_start = (start.board().by_color(Color::Black) & start.board().by_role(role)).count();

        for _ in 0..b_start.saturating_sub(b_now.count()) {
            cap_white.push(kind);
        }
        for _ in 0..w_start.saturating_sub(w_now.count()) {
            cap_black.push(kind);
        }
    }

    (cap_white, cap_black, white_mat - black_mat)
}

/// Builds a valid Chess960 starting position from a Scharnagl number `0..960`.
pub fn build_chess960_position(index: usize) -> Chess {
    let n = index % 960;
    let mut back_rank: [Option<Role>; 8] = [None; 8];

    // 1. Light-square bishop (files 1, 3, 5, 7)
    let b1 = (n % 4) * 2 + 1;
    back_rank[b1] = Some(Role::Bishop);
    let n = n / 4;

    // 2. Dark-square bishop (files 0, 2, 4, 6)
    let b2 = (n % 4) * 2;
    back_rank[b2] = Some(Role::Bishop);
    let n = n / 4;

    // 3. Queen in one of the 6 remaining empty squares
    let q_idx = n % 6;
    place_in_empty(&mut back_rank, q_idx, Role::Queen);
    let n = n / 6;

    // 4. Two knights in remaining 5 empty squares (10 combinations)
    const KNIGHT_TABLE: [(usize, usize); 10] = [
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (1, 2),
        (1, 3),
        (1, 4),
        (2, 3),
        (2, 4),
        (3, 4),
    ];
    let (k1, k2) = KNIGHT_TABLE[n % 10];
    // Place larger index first or compensate shift: placing k2 after k1 shrinks empty slots by 1.
    place_in_empty(&mut back_rank, k1, Role::Knight);
    place_in_empty(&mut back_rank, k2 - 1, Role::Knight);

    // 5. Remaining 3 empty squares are Rook, King, Rook (always R-K-R)
    place_in_empty(&mut back_rank, 0, Role::Rook);
    place_in_empty(&mut back_rank, 0, Role::King);
    place_in_empty(&mut back_rank, 0, Role::Rook);

    let mut board = Board::empty();
    let mut castling = Bitboard::EMPTY;
    for (file_idx, maybe_role) in back_rank.iter().enumerate() {
        let role = maybe_role.expect("all 8 back-rank squares filled");
        let file = File::new(file_idx as u32);
        let sq1 = Square::from_coords(file, Rank::First);
        let sq8 = Square::from_coords(file, Rank::Eighth);
        board.set_piece_at(sq1, role.of(Color::White));
        board.set_piece_at(sq8, role.of(Color::Black));
        board.set_piece_at(
            Square::from_coords(file, Rank::Second),
            Role::Pawn.of(Color::White),
        );
        board.set_piece_at(
            Square::from_coords(file, Rank::Seventh),
            Role::Pawn.of(Color::Black),
        );
        if role == Role::Rook {
            castling.add(sq1);
            castling.add(sq8);
        }
    }

    let setup = Setup {
        board,
        promoted: Bitboard::EMPTY,
        pockets: None,
        turn: Color::White,
        castling_rights: castling,
        ep_square: None,
        remaining_checks: None,
        halfmoves: 0,
        fullmoves: NonZeroU32::new(1).unwrap(),
    };

    Chess::from_setup(setup, CastlingMode::Chess960)
        .expect("Scharnagl setup is always a legal Chess960 position")
}

fn place_in_empty(rank: &mut [Option<Role>; 8], empty_nth: usize, role: Role) {
    let mut seen = 0usize;
    for slot in rank.iter_mut() {
        if slot.is_none() {
            if seen == empty_nth {
                *slot = Some(role);
                return;
            }
            seen += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> Coord {
        Coord::from_algebraic(s).unwrap()
    }

    #[test]
    fn initial_position_has_20_legal_moves() {
        let game = StandardRuleSet::new_classic();
        let mut total = 0;
        for idx in 0..64 {
            let coord = Coord::from_index(idx).unwrap();
            total += game.legal_targets_from(coord).len();
        }
        assert_eq!(total, 20);
        assert_eq!(game.turn(), Side::White);
        assert_eq!(game.outcome(), GameOutcome::Ongoing);
    }

    #[test]
    fn fools_mate_results_in_black_checkmate() {
        let mut game = StandardRuleSet::new_classic();
        game.apply_san_or_uci("f3").unwrap();
        game.apply_san_or_uci("e5").unwrap();
        game.apply_san_or_uci("g4").unwrap();
        let last = game.apply_san_or_uci("Qh4").unwrap();
        assert!(last.is_check);
        assert_eq!(game.outcome(), GameOutcome::Checkmate(Side::Black));
    }

    #[test]
    fn stalemate_detected() {
        // Black king on h8, White queen on f7, White king on g6 -> Black to move is stalemate
        let game = StandardRuleSet::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", GameMode::Classic)
            .unwrap();
        assert_eq!(game.outcome(), GameOutcome::Stalemate);
    }

    #[test]
    fn castling_and_en_passant_and_promotion_work() {
        let mut game = StandardRuleSet::new_classic();
        for mv in ["e4", "a6", "e5", "d5", "exd6"] {
            game.apply_san_or_uci(mv).unwrap();
        }
        let view = game.view_for(Side::White);
        // Black d5 pawn was captured en passant on d6
        assert!(view.at(c("d5")).piece.is_none());
        assert_eq!(view.at(c("d6")).piece, Some(Piece::new(Side::White, PieceKind::Pawn)));

        // Test castling via coordinates
        let mut castle_game =
            StandardRuleSet::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", GameMode::Classic)
                .unwrap();
        assert!(castle_game.legal_targets_from(c("e1")).contains(&c("g1")));
        assert!(castle_game.legal_targets_from(c("e1")).contains(&c("c1")));
        let m = castle_game.apply_move(c("e1"), c("g1"), None).unwrap();
        assert!(m.is_castle);
        let view = castle_game.view_for(Side::White);
        assert_eq!(view.at(c("g1")).piece, Some(Piece::new(Side::White, PieceKind::King)));
        assert_eq!(view.at(c("f1")).piece, Some(Piece::new(Side::White, PieceKind::Rook)));

        // Test pawn promotion
        let mut promo =
            StandardRuleSet::from_fen("7k/P7/8/8/8/8/8/7K w - - 0 1", GameMode::Classic).unwrap();
        assert!(promo.needs_promotion(c("a7"), c("a8")));
        let pm = promo.apply_move(c("a7"), c("a8"), Some(PieceKind::Knight)).unwrap();
        assert!(pm.is_promotion);
        assert_eq!(
            promo.view_for(Side::White).at(c("a8")).piece,
            Some(Piece::new(Side::White, PieceKind::Knight))
        );
    }

    #[test]
    fn chess960_generates_valid_positions_and_castles() {
        for idx in [0u64, 518, 959] {
            let game = StandardRuleSet::new_chess960(Some(idx));
            assert_eq!(game.mode(), GameMode::Chess960);
            assert_eq!(game.outcome(), GameOutcome::Ongoing);
        }
        // Position 518 is classic starting position!
        let pos518 = StandardRuleSet::new_chess960(Some(518));
        assert_eq!(
            pos518.current_fen(),
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        );
    }

    #[test]
    fn opening_detection_and_heatmap_and_time_travel() {
        let mut game = StandardRuleSet::new_classic();
        for mv in ["e4", "e5", "Nf3", "Nc6", "Bc4"] {
            game.apply_san_or_uci(mv).unwrap();
        }
        let view = game.view_for(Side::White);
        assert_eq!(view.opening_name.as_deref(), Some("Italian Game"));
        // f7 is attacked by Bc4 (1 white attacker) and defended by Ke8 (1 black attacker)
        let f7 = view.at(c("f7"));
        assert_eq!(f7.white_attackers, 1);
        assert_eq!(f7.black_attackers, 1);
        assert_eq!(f7.heat, 0);

        // Time-travel view & branch
        let ply2_view = game.view_at_ply(2, Side::White).unwrap();
        assert!(ply2_view.at(c("f3")).piece.is_none());
        assert!(game.branch_from_ply(2));
        assert_eq!(game.history().len(), 2);
        assert_eq!(game.turn(), Side::White);
    }
}
