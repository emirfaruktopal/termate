use crate::ruleset::RuleSet;
use crate::standard::StandardRuleSet;
use crate::types::GameMode;

#[derive(Debug, Clone)]
pub struct Puzzle {
    pub id: u16,
    pub theme: &'static str,
    pub rating: u16,
    pub fen: &'static str,
    pub solution_uci: &'static [&'static str],
    pub hint: &'static str,
}

pub fn builtin_puzzles() -> Vec<Puzzle> {
    vec![
        Puzzle {
            id: 1,
            theme: "Koridor Matı (Back-Rank)",
            rating: 850,
            fen: "6k1/5ppp/8/8/8/8/8/R6K w - - 0 1",
            solution_uci: &["a1a8"],
            hint: "Kaleyi 8. yataya indir!",
        },
        Puzzle {
            id: 2,
            theme: "Boğmaca Matı (Smothered)",
            rating: 1100,
            fen: "6rk/6pp/8/6N1/8/8/8/7K w - - 0 1",
            solution_uci: &["g5f7"],
            hint: "At köşedeki şahı boğabilir!",
        },
        Puzzle {
            id: 3,
            theme: "Vezir Matı",
            rating: 750,
            fen: "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4",
            solution_uci: &["h5f7"],
            hint: "Çoban matı: f7 karesi savunmasız!",
        },
        Puzzle {
            id: 4,
            theme: "At Çatalı (Royal Fork)",
            rating: 1050,
            fen: "4k3/8/8/4q3/8/5N2/8/4K3 w - - 0 1",
            solution_uci: &["f3e5"],
            hint: "Vezir tamamen boşta!",
        },
        Puzzle {
            id: 5,
            theme: "At Çatalı (Şah + Kale)",
            rating: 1200,
            fen: "r3k3/8/8/1N6/8/8/8/4K3 w - - 0 1",
            solution_uci: &["b5c7"],
            hint: "c7 karesinden hem a8 kaleye hem e8 şaha çatal!",
        },
        Puzzle {
            id: 6,
            theme: "Batarya Matı",
            rating: 950,
            fen: "5rk1/5ppp/8/8/8/2Q5/1B6/6K1 w - - 0 1",
            solution_uci: &["c3g7"],
            hint: "Fil b2'den g7'yi tutuyor, Vezir c3->g7 ile mat!",
        },
        Puzzle {
            id: 7,
            theme: "Kraliyet Çatalı (e6)",
            rating: 1150,
            fen: "4k3/2q5/8/8/3N4/8/8/4K3 w - - 0 1",
            solution_uci: &["d4e6"],
            hint: "e6 karesinden hem şaha hem vezire çatal!",
        },
        Puzzle {
            id: 8,
            theme: "Arap Matı (Arabian Mate)",
            rating: 1250,
            fen: "7k/R7/5N2/8/8/8/8/7K w - - 0 1",
            solution_uci: &["a7h7"],
            hint: "At g8 ve h7'yi koruyor, kale h7'ye!",
        },
        Puzzle {
            id: 9,
            theme: "Boden / Çift Fil Matı",
            rating: 1300,
            fen: "2kr4/ppp5/8/8/4B3/8/8/3B3K w - - 0 1",
            solution_uci: &["d1g4"],
            hint: "d1 filini g4 çaprazına çek!",
        },
        Puzzle {
            id: 10,
            theme: "İki Hamlede Koridor Matı",
            rating: 1350,
            fen: "3rr1k1/5ppp/8/8/8/8/3Q4/3R3K w - - 0 1",
            solution_uci: &["d2d8", "e8d8", "d1d8"],
            hint: "Vezir fedasıyla 8. yatayı aç!",
        },
        Puzzle {
            id: 11,
            theme: "Anastasia Matı",
            rating: 1400,
            fen: "7k/4N1p1/8/8/8/4R3/8/7K w - - 0 1",
            solution_uci: &["e3h3"],
            hint: "At g8 ve g6'yı kesiyor, kaleyi h-hattına kaydır!",
        },
        Puzzle {
            id: 12,
            theme: "Siyah ile Aptal Matı",
            rating: 700,
            fen: "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2",
            solution_uci: &["d8h4"],
            hint: "e1-h4 çaprazı tamamen açık!",
        },
        Puzzle {
            id: 13,
            theme: "Şiş (Skewer)",
            rating: 1100,
            fen: "4k3/8/8/4q3/8/8/8/4R2K w - - 0 1",
            solution_uci: &["e1e5"],
            hint: "Kale ile açık e-hattından veziri al!",
        },
        Puzzle {
            id: 14,
            theme: "Terfi ile Mat",
            rating: 1150,
            fen: "6k1/4Pppp/8/8/8/8/8/6K1 w - - 0 1",
            solution_uci: &["e7e8q"],
            hint: "Piyonu Vezire terfi ettir -> Mat!",
        },
        Puzzle {
            id: 15,
            theme: "Kaleyi Alarak Terfi Matı",
            rating: 1250,
            fen: "6rk/5Ppp/8/8/8/8/8/6RK w - - 0 1",
            solution_uci: &["f7g8q"],
            hint: "Kaleyi g8'de kırıp Vezir çık — g1 kalesi koruyor!",
        },
        Puzzle {
            id: 16,
            theme: "Kör Çift Kale Matı",
            rating: 1000,
            fen: "7k/R7/8/8/8/8/1R6/7K w - - 0 1",
            solution_uci: &["b2b8"],
            hint: "İki kale merdiveni tamamla!",
        },
        Puzzle {
            id: 17,
            theme: "Piyon + Vezir Matı",
            rating: 900,
            fen: "6k1/4P3/5K2/8/8/8/8/8 w - - 0 1",
            solution_uci: &["e7e8q"],
            hint: "Şah f6 destekliyor, e8'de vezir yap!",
        },
        Puzzle {
            id: 18,
            theme: "Siyah ile Koridor Matı",
            rating: 900,
            fen: "r5k1/8/8/8/8/8/5PPP/6K1 b - - 0 1",
            solution_uci: &["a8a1"],
            hint: "Kaleyi 1. yataya indir!",
        },
        Puzzle {
            id: 19,
            theme: "Vezir + At İşbirliği",
            rating: 1250,
            fen: "6k1/5ppp/8/6N1/8/8/7Q/7K w - - 0 1",
            solution_uci: &["h2h7"],
            hint: "At g5 ile h7'yi koruyor, vezir h7'ye!",
        },
        Puzzle {
            id: 20,
            theme: "Uzun Çapraz Matı",
            rating: 1150,
            fen: "6k1/5p1p/6p1/8/3Q4/2B5/8/6K1 w - - 0 1",
            solution_uci: &["d4h8"],
            hint: "Fil c3 ile uzun çaprazı tutuyor — Vezir h8'e!",
        },
    ]
}

/// Interactive Tactical Puzzle Rush session.
pub struct PuzzleSession {
    pub puzzles: Vec<Puzzle>,
    pub index: usize,
    pub step: usize,
    pub streak: u32,
    pub best_streak: u32,
    pub solved_count: u32,
    pub rules: StandardRuleSet,
    pub feedback: String,
    pub show_hint: bool,
}

impl PuzzleSession {
    pub fn new() -> Self {
        let puzzles = builtin_puzzles();
        let rules = StandardRuleSet::from_fen(puzzles[0].fen, GameMode::Classic)
            .unwrap_or_else(|_| StandardRuleSet::new_classic());
        Self {
            puzzles,
            index: 0,
            step: 0,
            streak: 0,
            best_streak: 0,
            solved_count: 0,
            rules,
            feedback: "En iyi hamleyi bul!".to_string(),
            show_hint: false,
        }
    }

    pub fn current(&self) -> &Puzzle {
        &self.puzzles[self.index % self.puzzles.len()]
    }

    pub fn load_index(&mut self, idx: usize) {
        self.index = idx % self.puzzles.len();
        self.step = 0;
        self.show_hint = false;
        let fen = self.puzzles[self.index].fen;
        self.rules = StandardRuleSet::from_fen(fen, GameMode::Classic)
            .unwrap_or_else(|_| StandardRuleSet::new_classic());
        self.feedback = format!(
            "Bulmaca #{} ({}) — Sıra: {}",
            self.current().id,
            self.current().theme,
            self.rules.turn()
        );
    }

    pub fn next_puzzle(&mut self) {
        self.load_index(self.index + 1);
    }

    pub fn try_move(
        &mut self,
        from: crate::types::Coord,
        to: crate::types::Coord,
        promo: Option<crate::types::PieceKind>,
    ) -> Result<bool, String> {
        let expected_uci = self
            .current()
            .solution_uci
            .get(self.step)
            .copied()
            .ok_or_else(|| "Bulmaca zaten çözüldü! (n ile sonraki)".to_string())?;

        let mut uci_try = format!("{from}{to}");
        if let Some(p) = promo {
            uci_try.push(p.letter().to_ascii_lowercase());
        }

        if uci_try == expected_uci || (promo.is_none() && expected_uci == format!("{from}{to}q")) {
            let played = self.rules.apply_move(from, to, promo)?;
            self.step += 1;
            if self.step >= self.current().solution_uci.len() {
                self.streak += 1;
                self.best_streak = self.best_streak.max(self.streak);
                self.solved_count += 1;
                self.feedback = format!("HARİKA! {} doğru — Bulmaca çözüldü! (n: Sonraki)", played.san);
                return Ok(true);
            }
            // Play opponent reply move automatically
            let opp_uci = self.current().solution_uci[self.step];
            let _ = self.rules.apply_san_or_uci(opp_uci);
            self.step += 1;
            if self.step >= self.current().solution_uci.len() {
                self.streak += 1;
                self.best_streak = self.best_streak.max(self.streak);
                self.solved_count += 1;
                self.feedback = "HARİKA! Seri devam ediyor! (n: Sonraki)".to_string();
                return Ok(true);
            }
            self.feedback = format!("Doğru ({})! Devamını bul...", played.san);
            Ok(false)
        } else {
            self.streak = 0;
            self.feedback = "Yanlış hamle! Tekrar dene veya 'i' ile ipucu al.".to_string();
            Ok(false)
        }
    }
}

impl Default for PuzzleSession {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_20_puzzles_have_valid_fens_and_legal_solutions() {
        let list = builtin_puzzles();
        assert!(list.len() >= 20);
        for p in &list {
            let mut rules = StandardRuleSet::from_fen(p.fen, GameMode::Classic)
                .unwrap_or_else(|e| panic!("Puzzle #{} bad FEN: {e}", p.id));
            assert!(
                !rules.outcome().is_over(),
                "Puzzle #{} is already over in initial FEN",
                p.id
            );
            for uci in p.solution_uci {
                rules
                    .apply_san_or_uci(uci)
                    .unwrap_or_else(|e| panic!("Puzzle #{} bad solution move {uci}: {e}", p.id));
            }
        }
    }
}
