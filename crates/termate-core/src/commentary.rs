use crate::types::{GameMode, PlayedMove, Side};

/// Stateful offline Turkish chess commentator ("Roast" / Hype box).
#[derive(Debug, Clone)]
pub struct Commentator {
    pub enabled: bool,
    pub last_line: String,
}

impl Default for Commentator {
    fn default() -> Self {
        Self {
            enabled: true,
            last_line: "Tahta kuruldu! Bakalım bugün kim kimi mat edecek?".to_string(),
        }
    }
}

impl Commentator {
    pub fn react_to_move(
        &mut self,
        played: &PlayedMove,
        mover: Side,
        mode: GameMode,
        prev_eval_cp: i32,
        new_eval_cp: i32,
        opening: Option<&str>,
    ) -> &str {
        if !self.enabled {
            return &self.last_line;
        }

        // Perspective-adjusted eval delta for `mover`
        let delta_for_mover = match mover {
            Side::White => new_eval_cp - prev_eval_cp,
            Side::Black => prev_eval_cp - new_eval_cp,
        };

        self.last_line = if mode == GameMode::Atomic && played.captured.is_some() {
            format!("BOOM! {} karesi atomik patlamayla buharlaştı!", played.to)
        } else if delta_for_mover <= -220 {
            format!(
                "Eyvah! {} hamlesi ağır hata ({} cp kayıp) — rakip bayram ediyor!",
                played.san, -delta_for_mover
            )
        } else if delta_for_mover >= 220 {
            format!("VAY BE! {} ile muazzam taktik darbe (+{} cp)!", played.san, delta_for_mover)
        } else if played.is_check {
            format!("{} ile ŞAH! Rakip şah nefes alamıyor.", played.san)
        } else if played.is_castle {
            "Şah güvenliğe çekildi, kaleler oyuna bağlanıyor.".to_string()
        } else if let Some(cap) = played.captured {
            if cap.kind.value_cp() >= 500 {
                format!("Büyük av! {} ile ağır taş tahtadan silindi!", played.san)
            } else {
                format!("{} karesinde temiz bir takas.", played.to)
            }
        } else if played.ply == 4 {
            if let Some(op) = opening {
                format!("Açılış belirlendi: {op}. Şimdi plan zamanı!")
            } else {
                "Merkez mücadelesi kızışıyor!".to_string()
            }
        } else {
            let quips = [
                "Taşlar sessizce mevzileniyor...",
                "İlginç bir tercih, tuzak kokusu var.",
                "Rakip şu an hesap makinesini çıkarmış olabilir.",
                "Tempo önemli; her kare altın değerinde.",
            ];
            quips[played.ply % quips.len()].to_string()
        };

        &self.last_line
    }

    pub fn react_to_duck(&mut self, sq: &str) {
        if self.enabled {
            self.last_line = format!("Vak vak! Ördek {sq} karesine çivilendi, yollar kapandı.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Coord, Piece, PieceKind};

    #[test]
    fn commentator_detects_blunder_and_atomic_blast() {
        let mut c = Commentator::default();
        let mv = PlayedMove {
            ply: 5,
            san: "Qh5".into(),
            uci: "d1h5".into(),
            from: Coord::from_algebraic("d1").unwrap(),
            to: Coord::from_algebraic("h5").unwrap(),
            captured: None,
            is_check: false,
            is_castle: false,
            is_promotion: false,
            fen_after: String::new(),
        };
        let line = c.react_to_move(&mv, Side::White, GameMode::Classic, 100, -300, None);
        assert!(line.contains("ağır hata"));

        let cap = PlayedMove {
            captured: Some(Piece::new(Side::Black, PieceKind::Pawn)),
            ..mv
        };
        let boom = c.react_to_move(&cap, Side::White, GameMode::Atomic, 0, 0, None);
        assert!(boom.contains("BOOM"));
    }
}
