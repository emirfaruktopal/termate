use crate::types::PlayedMove;

struct OpeningEntry {
    moves: &'static [&'static str],
    name: &'static str,
}

const OPENINGS: &[OpeningEntry] = &[
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6", "O-O", "Be7"], name: "Ruy Lopez: Closed" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nc6", "Bb5", "a6"], name: "Ruy Lopez: Morphy Defense" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nc6", "Bb5", "Nf6"], name: "Ruy Lopez: Berlin Defense" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nc6", "Bb5"], name: "Ruy Lopez (Spanish)" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nc6", "Bc4", "Nf6", "Ng5"], name: "Italian Game: Fried Liver Attack" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5", "c3"], name: "Italian Game: Giuoco Piano" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5", "b4"], name: "Italian Game: Evans Gambit" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nc6", "Bc4", "Nf6"], name: "Italian Game: Two Knights Defense" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nc6", "Bc4"], name: "Italian Game" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nc6", "d4"], name: "Scotch Game" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "Nf6"], name: "Petrov's Defense" },
    OpeningEntry { moves: &["e4", "e5", "Nf3", "d6"], name: "Philidor Defense" },
    OpeningEntry { moves: &["e4", "e5", "Nc3"], name: "Vienna Game" },
    OpeningEntry { moves: &["e4", "e5", "f4", "exf4"], name: "King's Gambit Accepted" },
    OpeningEntry { moves: &["e4", "e5", "f4"], name: "King's Gambit" },
    OpeningEntry { moves: &["e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4", "Nf6", "Nc3", "a6"], name: "Sicilian Defense: Najdorf" },
    OpeningEntry { moves: &["e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4", "Nf6", "Nc3", "g6"], name: "Sicilian Defense: Dragon" },
    OpeningEntry { moves: &["e4", "c5", "Nf3", "Nc6", "d4", "cxd4", "Nxd4"], name: "Sicilian Defense: Open" },
    OpeningEntry { moves: &["e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4"], name: "Sicilian Defense: Open" },
    OpeningEntry { moves: &["e4", "c5", "c3"], name: "Sicilian Defense: Alapin" },
    OpeningEntry { moves: &["e4", "c5", "Nc3"], name: "Sicilian Defense: Closed" },
    OpeningEntry { moves: &["e4", "c5"], name: "Sicilian Defense" },
    OpeningEntry { moves: &["e4", "e6", "d4", "d5", "Nc3"], name: "French Defense: Classical" },
    OpeningEntry { moves: &["e4", "e6", "d4", "d5", "e5"], name: "French Defense: Advance" },
    OpeningEntry { moves: &["e4", "e6", "d4", "d5", "exd5"], name: "French Defense: Exchange" },
    OpeningEntry { moves: &["e4", "e6", "d4", "d5", "Nd2"], name: "French Defense: Tarrasch" },
    OpeningEntry { moves: &["e4", "e6"], name: "French Defense" },
    OpeningEntry { moves: &["e4", "c6", "d4", "d5", "Nc3"], name: "Caro-Kann Defense: Classical" },
    OpeningEntry { moves: &["e4", "c6", "d4", "d5", "e5"], name: "Caro-Kann Defense: Advance" },
    OpeningEntry { moves: &["e4", "c6"], name: "Caro-Kann Defense" },
    OpeningEntry { moves: &["e4", "d5", "exd5", "Qxd5"], name: "Scandinavian Defense: Main Line" },
    OpeningEntry { moves: &["e4", "d5"], name: "Scandinavian Defense" },
    OpeningEntry { moves: &["e4", "d6", "d4", "Nf6", "Nc3", "g6"], name: "Pirc Defense" },
    OpeningEntry { moves: &["e4", "Nf6"], name: "Alekhine's Defense" },
    OpeningEntry { moves: &["d4", "d5", "c4", "e6", "Nc3", "Nf6"], name: "Queen's Gambit Declined" },
    OpeningEntry { moves: &["d4", "d5", "c4", "c6"], name: "Slav Defense" },
    OpeningEntry { moves: &["d4", "d5", "c4", "dxc4"], name: "Queen's Gambit Accepted" },
    OpeningEntry { moves: &["d4", "d5", "c4"], name: "Queen's Gambit" },
    OpeningEntry { moves: &["d4", "d5", "Bf4"], name: "London System" },
    OpeningEntry { moves: &["d4", "Nf6", "c4", "g6", "Nc3", "Bg7"], name: "King's Indian Defense" },
    OpeningEntry { moves: &["d4", "Nf6", "c4", "g6", "Nc3", "d5"], name: "Grünfeld Defense" },
    OpeningEntry { moves: &["d4", "Nf6", "c4", "e6", "Nc3", "Bb4"], name: "Nimzo-Indian Defense" },
    OpeningEntry { moves: &["d4", "Nf6", "c4", "e6", "Nf3", "b6"], name: "Queen's Indian Defense" },
    OpeningEntry { moves: &["d4", "Nf6", "c4", "e6", "g3"], name: "Catalan Opening" },
    OpeningEntry { moves: &["d4", "Nf6", "c4", "c5"], name: "Benoni Defense" },
    OpeningEntry { moves: &["d4", "f5"], name: "Dutch Defense" },
    OpeningEntry { moves: &["c4", "e5"], name: "English Opening: Reversed Sicilian" },
    OpeningEntry { moves: &["c4", "c5"], name: "English Opening: Symmetrical" },
    OpeningEntry { moves: &["c4"], name: "English Opening" },
    OpeningEntry { moves: &["Nf3", "d5"], name: "Réti Opening" },
    OpeningEntry { moves: &["f4"], name: "Bird's Opening" },
    OpeningEntry { moves: &["b3"], name: "Nimzo-Larsen Attack" },
    OpeningEntry { moves: &["e4"], name: "King's Pawn Opening" },
    OpeningEntry { moves: &["d4"], name: "Queen's Pawn Opening" },
];

/// Detects the deepest matching ECO opening name from the move history.
pub fn detect_opening(history: &[PlayedMove]) -> Option<&'static str> {
    if history.is_empty() {
        return None;
    }

    let mut best: Option<(usize, &'static str)> = None;
    for entry in OPENINGS {
        if history.len() < entry.moves.len() {
            continue;
        }
        let matches = entry
            .moves
            .iter()
            .zip(history.iter())
            .all(|(expected, played)| played.san == *expected);
        if matches {
            let len = entry.moves.len();
            if best.is_none_or(|(best_len, _)| len > best_len) {
                best = Some((len, entry.name));
            }
        }
    }

    best.map(|(_, name)| name)
}
