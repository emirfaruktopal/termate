use crate::standard::StandardRuleSet;
use crate::ruleset::RuleSet;
use crate::types::{Coord, GameMode, PieceKind, Side};

/// Curated historic GM match for "Guess the GM Move".
#[derive(Debug, Clone)]
pub struct GmGame {
    pub title: String,
    pub players: String,
    pub year: u16,
    pub winner_side: Side,
    pub moves: Vec<String>,
}

pub fn builtin_gm_games() -> Vec<GmGame> {
    vec![
        GmGame {
            title: "Opera Game".into(),
            players: "Paul Morphy vs Duke Karl / Count Isouard".into(),
            year: 1858,
            winner_side: Side::White,
            moves: words("e4 e5 Nf3 d6 d4 Bg4 dxe5 Bxf3 Qxf3 dxe5 Bc4 Nf6 Qb3 Qe7 Nc3 c6 Bg5 b5 Nxb5 cxb5 Bxb5+ Nbd7 O-O-O Rd8 Rxd7 Rxd7 Rd1 Qe6 Bxd7+ Nxd7 Qb8+ Nxb8 Rd8#"),
        },
        GmGame {
            title: "The Evergreen Game".into(),
            players: "Adolf Anderssen vs Jean Dufresne".into(),
            year: 1852,
            winner_side: Side::White,
            moves: words("e4 e5 Nf3 Nc6 Bc4 Bc5 b4 Bxb4 c3 Ba5 d4 exd4 O-O d3 Qb3 Qf6 e5 Qg6 Re1 Nge7 Ba3 b5 Qxb5 Rb8 Qa4 Bb6 Nbd2 Bb7 Ne4 Qf5 Bxd3 Qh5 Nf6+ gxf6 exf6 Rg8 Rad1 Qxf3 Rxe7+ Nxe7 Qxd7+ Kxd7 Bf5+ Ke8 Bd7+ Kf8 Bxe7#"),
        },
        GmGame {
            title: "Game of the Century".into(),
            players: "Donald Byrne vs Bobby Fischer".into(),
            year: 1956,
            winner_side: Side::Black,
            moves: words("Nf3 Nf6 c4 g6 Nc3 Bg7 d4 O-O Bf4 d5 Qb3 dxc4 Qxc4 c6 e4 Nbd7 Rd1 Nb6 Qc5 Bg4 Bg5 Na4 Qa3 Nxc3 bxc3 Nxe4 Bxe7 Qb6 Bc4 Nxc3 Bc5 Rfe8+ Kf1 Be6 Bxb6 Bxc4+ Kg1 Ne2+ Kf1 Nxd4+ Kg1 Ne2+ Kf1 Nc3+ Kg1 axb6 Qb4 Ra4 Qxb6 Nxd1 h3 Rxa2 Kh2 Nxf2 Re1 Rxe1 Qd8+ Bf8 Nxe1 Bd5 Nf3 Ne4 Qb8 b5 h4 h5 Ne5 Kg7 Kg1 Bc5+ Kf1 Ng3+ Ke1 Bb4+ Kd1 Bb3+ Kc1 Ne2+ Kb1 Nc3+ Kc1 Rc2#"),
        },
        GmGame {
            title: "Kasparov's Immortal".into(),
            players: "Garry Kasparov vs Veselin Topalov".into(),
            year: 1999,
            winner_side: Side::White,
            moves: words("e4 d6 d4 Nf6 Nc3 g6 Be3 Bg7 Qd2 c6 f3 b5 Nge2 Nbd7 Bh6 Bxh6 Qxh6 Bb7 a3 e5 O-O-O Qe7 Kb1 a6 Nc1 O-O-O Nb3 exd4 Rxd4 c5 Rd1 Nb6 g3 Kb8 Na5 Ba8 Bh3 d5 Qf4+ Ka7 Rhe1 d4 Nd5 Nbxd5 exd5 Qd6 Rxd4 cxd4 Re7+ Kb6 Qxd4+ Kxa5 b4+ Ka4 Qc3 Qxd5 Ra7 Bb7 Rxb7 Qc4 Qxf6 Kxa3 Qxa6+ Kxb4 c3+ Kxc3 Qa1+ Kd2 Qb2+ Kd1 Bf1 Rd2 Rd7 Rxd7 Bxc4 bxc4 Qxh8 Rd3 Qa8 c3 Qa4+ Ke1 f4 f5 Kc1 Rd2 Qa7"),
        },
        GmGame {
            title: "Tal's Brilliancy".into(),
            players: "Mikhail Tal vs Johann Hjartarson".into(),
            year: 1987,
            winner_side: Side::White,
            moves: words("e4 e5 Nf3 Nc6 Bb5 a6 Ba4 Nf6 O-O Be7 Re1 b5 Bb3 d6 c3 O-O h3 Bb7 d4 Re8 Nbd2 Bf8 a4 h6 Bc2 exd4 cxd4 Nb4 Bb1 c5 d5 Nd7 Ra3 c4 Nd4 Qf6 Nf5 Nc5 axb5 axb5 Rg3 Kh8 Nf3 Ncd3 Bxd3 Nxd3 Ng5 g6 Nxf7+ Qxf7 Nxh6 Bxh6 Bxh6 Qxf2+ Kh2 Qxe1 Qg4"),
        },
        GmGame {
            title: "Spassky vs Fischer (Game 6)".into(),
            players: "Bobby Fischer vs Boris Spassky".into(),
            year: 1972,
            winner_side: Side::White,
            moves: words("c4 e6 Nf3 d5 d4 Nf6 Nc3 Be7 Bg5 O-O e3 h6 Bh4 b6 cxd5 Nxd5 Bxe7 Qxe7 Nxd5 exd5 Rc1 Be6 Qa4 c5 Qa3 Rc8 Bb5 a6 dxc5 bxc5 O-O Ra7 Be2 Nd7 Nd4 Qf8 Nxe6 fxe6 e4 d4 f4 Qe7 e5 Rb8 Bc4 Kh8 Qh3 Nf8 b3 a5 f5 exf5 Rxf5 Nh7 Rcf1 Qd8 Qg3 Re7 h4 Rbb7 e6 Rbc7 Qe5 Qe8 a4 Qd8 R1f2 Qe8 R2f3 Qd8 Bd3 Qe8 Qe4 Nf6 Rxf6 gxf6 Rxf6 Kg8 Bc4 Kh8 Qf4"),
        },
    ]
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

/// Parses move tokens from standard PGN text (stripping headers, comments `{...}`, numbers `1.`).
pub fn load_pgn_moves(pgn: &str) -> Vec<String> {
    let mut cleaned = String::with_capacity(pgn.len());
    let mut in_brace = false;
    let mut in_paren = 0usize;

    for line in pgn.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && !in_brace && in_paren == 0 {
            continue;
        }
        for ch in trimmed.chars() {
            match ch {
                '{' => in_brace = true,
                '}' => in_brace = false,
                '(' if !in_brace => in_paren += 1,
                ')' if !in_brace && in_paren > 0 => in_paren -= 1,
                _ if !in_brace && in_paren == 0 => cleaned.push(ch),
                _ => {}
            }
        }
        cleaned.push(' ');
    }

    cleaned
        .split_whitespace()
        .filter(|tok| {
            !tok.ends_with('.')
                && !tok.starts_with('$')
                && !matches!(*tok, "1-0" | "0-1" | "1/2-1/2" | "*")
        })
        .map(|tok| {
            // Handle tokens like "1.e4"
            if let Some(idx) = tok.rfind('.') {
                tok[idx + 1..].to_string()
            } else {
                tok.to_string()
            }
        })
        .filter(|t| !t.is_empty())
        .collect()
}

/// Interactive "Guess the GM Move" training session.
pub struct GuessSession {
    pub title: String,
    pub players: String,
    pub winner_side: Side,
    pub moves: Vec<String>,
    pub ply_index: usize,
    pub score: i32,
    pub total_guesses: u32,
    pub exact_matches: u32,
    pub rules: StandardRuleSet,
    pub last_feedback: String,
}

impl GuessSession {
    pub fn new(game: GmGame) -> Self {
        let mut session = Self {
            title: format!("{} ({})", game.title, game.year),
            players: game.players.to_string(),
            winner_side: game.winner_side,
            moves: game.moves,
            ply_index: 0,
            score: 0,
            total_guesses: 0,
            exact_matches: 0,
            rules: StandardRuleSet::new_classic(),
            last_feedback: "Açılış hamleleri geçildi — Büyükustanın sıradaki hamlesini tahmin et!"
                .to_string(),
        };
        // Fast-forward first 6 plies (3 moves) so player guesses meaningful middlegame/tactical moves!
        session.advance_non_target_plies(6);
        session
    }

    pub fn from_pgn_str(title: &str, pgn_text: &str) -> Result<Self, String> {
        let moves = load_pgn_moves(pgn_text);
        if moves.len() < 8 {
            return Err("PGN içinde yeterli hamle bulunamadı".to_string());
        }
        Ok(Self::new(GmGame {
            title: title.to_string(),
            players: "Özel PGN Maçı".to_string(),
            year: 2026,
            winner_side: Side::White,
            moves,
        }))
    }

    pub fn is_finished(&self) -> bool {
        self.ply_index >= self.moves.len()
    }

    fn advance_non_target_plies(&mut self, min_ply: usize) {
        while self.ply_index < self.moves.len()
            && (self.ply_index < min_ply || self.rules.turn() != self.winner_side)
        {
            let san = &self.moves[self.ply_index];
            if self.rules.apply_san_or_uci(san).is_err() {
                self.ply_index = self.moves.len();
                break;
            }
            self.ply_index += 1;
        }
    }

    /// Evaluates player's guessed move `(from, to, promo)` against the GM's actual move.
    pub fn submit_guess(
        &mut self,
        from: Coord,
        to: Coord,
        promo: Option<PieceKind>,
    ) -> Result<(), String> {
        if self.is_finished() {
            return Err("Bu maç tamamlandı!".to_string());
        }
        let expected_san = self.moves[self.ply_index].clone();

        // Test player's move on a probe board to extract SAN without mutating yet
        let mut probe = StandardRuleSet::from_fen(&self.rules.current_fen(), GameMode::Classic)?;
        let player_mv = probe.apply_move(from, to, promo)?;
        let expected_clean = expected_san.trim_end_matches(['+', '#']);

        self.total_guesses += 1;
        if player_mv.san == expected_clean {
            self.exact_matches += 1;
            self.score += 100;
            self.last_feedback = format!(
                "TAM İSABET! Büyükusta da {} oynadı (+100 puan)",
                expected_san
            );
        } else {
            self.score += 20;
            self.last_feedback = format!(
                "Sen: {} | Büyükusta: {} (+20 puan)",
                player_mv.san, expected_san
            );
        }

        // Advance actual board along the historic game
        let _ = self.rules.apply_san_or_uci(&expected_san);
        self.ply_index += 1;
        self.advance_non_target_plies(self.ply_index);
        Ok(())
    }

    pub fn skip_move(&mut self) {
        if self.is_finished() {
            return;
        }
        let expected = self.moves[self.ply_index].clone();
        self.last_feedback = format!("Atlandı — Ustanın hamlesi: {expected}");
        let _ = self.rules.apply_san_or_uci(&expected);
        self.ply_index += 1;
        self.advance_non_target_plies(self.ply_index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_gm_games_replay_legally() {
        for g in builtin_gm_games() {
            let mut rules = StandardRuleSet::new_classic();
            for san in &g.moves {
                rules
                    .apply_san_or_uci(san)
                    .unwrap_or_else(|e| panic!("{} failed at {}: {e}", g.title, san));
            }
        }
    }

    #[test]
    fn pgn_parser_strips_headers_comments_and_results() {
        let pgn = r#"
[Event "Test"]
[White "A"]

1. e4 {best} e5 (1... c5) 2. Nf3 Nc6 3. Bb5 a6 1-0
"#;
        let moves = load_pgn_moves(pgn);
        assert_eq!(moves, vec!["e4", "e5", "Nf3", "Nc6", "Bb5", "a6"]);
    }
}
