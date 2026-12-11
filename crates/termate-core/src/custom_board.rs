use crate::types::{Coord, Piece, PieceKind, Side};
use std::fmt::Write;

/// Lightweight 64-square board used by variant rule engines (Eclipse, Atomic, Duck, KungFu, Protocol).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomBoard {
    pub cells: [Option<Piece>; 64],
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MoveOpts {
    pub duck: Option<Coord>,
    pub allow_king_capture: bool,
    pub phantom_pawn_side: Option<Side>,
    pub sniper_bishop_side: Option<Side>,
}

impl CustomBoard {
    pub fn empty() -> Self {
        Self { cells: [None; 64] }
    }

    pub fn standard_initial() -> Self {
        let mut b = Self::empty();
        let back = [
            PieceKind::Rook,
            PieceKind::Knight,
            PieceKind::Bishop,
            PieceKind::Queen,
            PieceKind::King,
            PieceKind::Bishop,
            PieceKind::Knight,
            PieceKind::Rook,
        ];
        for (file, &kind) in back.iter().enumerate() {
            let f = file as u8;
            b.set(Coord::new(f, 0).unwrap(), Some(Piece::new(Side::White, kind)));
            b.set(
                Coord::new(f, 1).unwrap(),
                Some(Piece::new(Side::White, PieceKind::Pawn)),
            );
            b.set(
                Coord::new(f, 6).unwrap(),
                Some(Piece::new(Side::Black, PieceKind::Pawn)),
            );
            b.set(Coord::new(f, 7).unwrap(), Some(Piece::new(Side::Black, kind)));
        }
        b
    }

    pub fn at(&self, coord: Coord) -> Option<Piece> {
        self.cells[coord.to_index()]
    }

    pub fn set(&mut self, coord: Coord, piece: Option<Piece>) {
        self.cells[coord.to_index()] = piece;
    }

    pub fn find_king(&self, side: Side) -> Option<Coord> {
        for (idx, cell) in self.cells.iter().enumerate() {
            if let Some(p) = cell {
                if p.side == side && p.kind == PieceKind::King {
                    return Coord::from_index(idx);
                }
            }
        }
        None
    }

    pub fn pseudo_targets(&self, from: Coord, opts: MoveOpts) -> Vec<Coord> {
        let Some(piece) = self.at(from) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let f = from.file as i8;
        let r = from.rank as i8;

        let blocked_by_duck = |c: Coord| opts.duck == Some(c);

        match piece.kind {
            PieceKind::Pawn => {
                let dir: i8 = match piece.side {
                    Side::White => 1,
                    Side::Black => -1,
                };
                let start_rank: i8 = match piece.side {
                    Side::White => 1,
                    Side::Black => 6,
                };
                let can_leap = opts.phantom_pawn_side == Some(piece.side);

                if let Some(one) = step_coord(f, r + dir) {
                    if self.at(one).is_none() && !blocked_by_duck(one) {
                        out.push(one);
                        if r == start_rank {
                            if let Some(two) = step_coord(f, r + dir * 2) {
                                if self.at(two).is_none() && !blocked_by_duck(two) {
                                    out.push(two);
                                }
                            }
                        }
                    } else if can_leap && !blocked_by_duck(one) {
                        // Phantom Pawn can hop over a single blocking piece in front of it.
                        if let Some(two) = step_coord(f, r + dir * 2) {
                            if self.at(two).is_none() && !blocked_by_duck(two) {
                                out.push(two);
                            }
                        }
                    }
                }

                for df in [-1i8, 1] {
                    if let Some(diag) = step_coord(f + df, r + dir) {
                        if !blocked_by_duck(diag)
                            && self.at(diag).is_some_and(|p| p.side != piece.side)
                        {
                            out.push(diag);
                        }
                    }
                }
            }
            PieceKind::Knight => {
                const JUMPS: [(i8, i8); 8] = [
                    (-2, -1),
                    (-2, 1),
                    (-1, -2),
                    (-1, 2),
                    (1, -2),
                    (1, 2),
                    (2, -1),
                    (2, 1),
                ];
                for (df, dr) in JUMPS {
                    if let Some(to) = step_coord(f + df, r + dr) {
                        if blocked_by_duck(to) {
                            continue;
                        }
                        if self.at(to).is_none_or(|p| p.side != piece.side) {
                            out.push(to);
                        }
                    }
                }
            }
            PieceKind::Bishop | PieceKind::Rook | PieceKind::Queen => {
                let dirs: &[(i8, i8)] = match piece.kind {
                    PieceKind::Bishop => &[(-1, -1), (-1, 1), (1, -1), (1, 1)],
                    PieceKind::Rook => &[(-1, 0), (1, 0), (0, -1), (0, 1)],
                    PieceKind::Queen => &[
                        (-1, -1),
                        (-1, 1),
                        (1, -1),
                        (1, 1),
                        (-1, 0),
                        (1, 0),
                        (0, -1),
                        (0, 1),
                    ],
                    _ => &[],
                };
                let sniper = piece.kind == PieceKind::Bishop
                    && opts.sniper_bishop_side == Some(piece.side);

                for &(df, dr) in dirs {
                    let mut cf = f + df;
                    let mut cr = r + dr;
                    while let Some(to) = step_coord(cf, cr) {
                        if blocked_by_duck(to) {
                            break;
                        }
                        match self.at(to) {
                            None => out.push(to),
                            Some(occ) if occ.side != piece.side => {
                                out.push(to);
                                break;
                            }
                            Some(_) => {
                                if sniper {
                                    // Passes through friendly piece without landing on it.
                                    cf += df;
                                    cr += dr;
                                    continue;
                                }
                                break;
                            }
                        }
                        cf += df;
                        cr += dr;
                    }
                }
            }
            PieceKind::King => {
                for df in -1..=1 {
                    for dr in -1..=1 {
                        if df == 0 && dr == 0 {
                            continue;
                        }
                        if let Some(to) = step_coord(f + df, r + dr) {
                            if blocked_by_duck(to) {
                                continue;
                            }
                            match self.at(to) {
                                None => out.push(to),
                                Some(occ)
                                    if occ.side != piece.side && opts.allow_king_capture =>
                                {
                                    out.push(to);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }

        out
    }

    /// Counts how many pieces of `attacker_side` attack square `sq`.
    pub fn attackers_at(&self, sq: Coord, attacker_side: Side, opts: MoveOpts) -> u8 {
        let mut count = 0u8;
        for idx in 0..64 {
            let from = Coord::from_index(idx).expect("0..64");
            let Some(p) = self.cells[idx] else {
                continue;
            };
            if p.side != attacker_side {
                continue;
            }
            if p.kind == PieceKind::Pawn {
                let dir = if attacker_side == Side::White { 1i8 } else { -1 };
                if (from.rank as i8 + dir) == sq.rank as i8
                    && (from.file as i8 - sq.file as i8).abs() == 1
                    && opts.duck != Some(sq)
                {
                    count += 1;
                }
            } else if self.pseudo_targets(from, opts).contains(&sq) {
                count += 1;
            }
        }
        count
    }

    pub fn to_fen(&self, turn: Side, ply: usize) -> String {
        let mut out = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0u8;
            for file in 0..8 {
                let c = Coord::new(file, rank).unwrap();
                match self.at(c) {
                    None => empty += 1,
                    Some(p) => {
                        if empty > 0 {
                            let _ = write!(out, "{empty}");
                            empty = 0;
                        }
                        let ch = p.kind.letter();
                        let ch = match p.side {
                            Side::White => ch,
                            Side::Black => ch.to_ascii_lowercase(),
                        };
                        out.push(ch);
                    }
                }
            }
            if empty > 0 {
                let _ = write!(out, "{empty}");
            }
            if rank > 0 {
                out.push('/');
            }
        }
        let turn_ch = match turn {
            Side::White => 'w',
            Side::Black => 'b',
        };
        let fullmove = (ply / 2) + 1;
        let _ = write!(out, " {turn_ch} - - 0 {fullmove}");
        out
    }
}

pub fn step_coord(file: i8, rank: i8) -> Option<Coord> {
    if (0..8).contains(&file) && (0..8).contains(&rank) {
        Coord::new(file as u8, rank as u8)
    } else {
        None
    }
}

pub fn compute_custom_captures(
    start: &CustomBoard,
    current: &CustomBoard,
) -> (Vec<PieceKind>, Vec<PieceKind>, i32) {
    let roles = [
        PieceKind::Queen,
        PieceKind::Rook,
        PieceKind::Bishop,
        PieceKind::Knight,
        PieceKind::Pawn,
    ];
    let count_role = |board: &CustomBoard, side: Side, kind: PieceKind| -> usize {
        board
            .cells
            .iter()
            .filter(|c| **c == Some(Piece::new(side, kind)))
            .count()
    };

    let mut cap_white = Vec::new();
    let mut cap_black = Vec::new();
    let mut w_mat = 0i32;
    let mut b_mat = 0i32;

    for kind in roles {
        let w_now = count_role(current, Side::White, kind);
        let b_now = count_role(current, Side::Black, kind);
        w_mat += (w_now as i32) * kind.value_cp();
        b_mat += (b_now as i32) * kind.value_cp();

        let w_start = count_role(start, Side::White, kind);
        let b_start = count_role(start, Side::Black, kind);

        for _ in 0..b_start.saturating_sub(b_now) {
            cap_white.push(kind);
        }
        for _ in 0..w_start.saturating_sub(w_now) {
            cap_black.push(kind);
        }
    }

    (cap_white, cap_black, w_mat - b_mat)
}

pub fn needs_pawn_promo(piece: Piece, to: Coord) -> bool {
    piece.kind == PieceKind::Pawn
        && ((piece.side == Side::White && to.rank == 7)
            || (piece.side == Side::Black && to.rank == 0))
}

pub fn parse_uci_like(input: &str) -> Option<(Coord, Coord, Option<PieceKind>)> {
    let s = input.trim();
    if s.len() < 4 || s.len() > 5 {
        return None;
    }
    let from = Coord::from_algebraic(&s[0..2])?;
    let to = Coord::from_algebraic(&s[2..4])?;
    let promo = if s.len() == 5 {
        match s.as_bytes()[4].to_ascii_lowercase() {
            b'q' => Some(PieceKind::Queen),
            b'r' => Some(PieceKind::Rook),
            b'b' => Some(PieceKind::Bishop),
            b'n' => Some(PieceKind::Knight),
            _ => return None,
        }
    } else {
        None
    };
    Some((from, to, promo))
}
