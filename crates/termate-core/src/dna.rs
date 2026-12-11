use serde::{Deserialize, Serialize};
use std::path::Path;

/// Persistent player style telemetry used to calculate Grandmaster Twin DNA.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaystyleStats {
    pub games_played: u32,
    pub wins: u32,
    pub total_moves: u32,
    pub captures: u32,
    pub checks: u32,
    pub castles: u32,
    pub sacrifices_or_swings: u32,
    pub puzzles_solved: u32,
}

impl PlaystyleStats {
    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn gm_twin_report(&self) -> GmTwinReport {
        let moves = self.total_moves.max(1) as f32;
        let games = self.games_played.max(1) as f32;

        let aggression = ((self.checks as f32 + self.sacrifices_or_swings as f32 * 2.0) / moves
            * 10.0)
            .clamp(0.0, 1.0);
        let sharpness = (self.captures as f32 / moves * 3.5).clamp(0.0, 1.0);
        let solidity = (self.castles as f32 / games).clamp(0.0, 1.0);
        let precision = (self.wins as f32 / games * 0.7
            + (self.puzzles_solved as f32 / 20.0).min(0.3))
        .clamp(0.0, 1.0);

        let raw = [
            (
                "Mikhail Tal",
                "Feda ve kaos ustası",
                0.25 + aggression * 0.55 + sharpness * 0.25,
            ),
            (
                "José Raúl Capablanca",
                "Sade, akıcı ve kusursuz oyun sonu",
                0.25 + solidity * 0.45 + precision * 0.35 - aggression * 0.15,
            ),
            (
                "Bobby Fischer",
                "Keskin hazırlık ve acımasız baskı",
                0.25 + precision * 0.40 + sharpness * 0.35,
            ),
            (
                "Tigran Petrosian",
                "Demir savunma ve profilaksi",
                0.25 + solidity * 0.60 - sharpness * 0.15,
            ),
            (
                "Magnus Carlsen",
                "Pratik üstünlük ve bitmeyen dayanıklılık",
                0.30 + precision * 0.45 + (1.0 - (aggression - 0.5).abs()) * 0.25,
            ),
        ];

        let sum: f32 = raw.iter().map(|(_, _, v)| v.max(0.05)).sum();
        let mut entries: Vec<GmAffinity> = raw
            .into_iter()
            .map(|(name, trait_desc, v)| GmAffinity {
                name,
                trait_desc,
                percent: ((v.max(0.05) / sum) * 100.0).round() as u8,
            })
            .collect();
        entries.sort_by_key(|e| std::cmp::Reverse(e.percent));

        let top = entries[0].name;
        let summary = format!(
            "Oyun stilin en çok {top} ile örtüşüyor ({} maç, {} bulmaca).",
            self.games_played, self.puzzles_solved
        );

        GmTwinReport { entries, summary }
    }
}

#[derive(Debug, Clone)]
pub struct GmAffinity {
    pub name: &'static str,
    pub trait_desc: &'static str,
    pub percent: u8,
}

#[derive(Debug, Clone)]
pub struct GmTwinReport {
    pub entries: Vec<GmAffinity>,
    pub summary: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggressive_stats_match_tal_or_fischer_near_top() {
        let stats = PlaystyleStats {
            games_played: 10,
            wins: 7,
            total_moves: 200,
            captures: 80,
            checks: 40,
            castles: 4,
            sacrifices_or_swings: 15,
            puzzles_solved: 10,
        };
        let report = stats.gm_twin_report();
        assert_eq!(report.entries.len(), 5);
        assert!(report.entries[0].percent >= report.entries[4].percent);
        assert_eq!(report.entries[0].name, "Mikhail Tal");
    }
}
