use crate::personality::{AiDifficulty, AiPersonality};
use crate::search::{AiEngine, EngineConfig, SearchResult};
use termate_core::{Coord, GameMode, PieceKind, RuleSet, Side};
use rand::Rng;

/// Finds a smart move for ANY `RuleSet` mode (Classic, Chess960, Eclipse, Atomic, Duck, KungFu, Protocol, Blindfold).
pub fn find_move_for_rules(
    rules: &dyn RuleSet,
    side: Side,
    cfg: EngineConfig,
) -> Result<SearchResult, String> {
    match rules.mode() {
        GameMode::Classic | GameMode::Chess960 | GameMode::Blindfold => {
            AiEngine::find_best_move(&rules.current_fen(), cfg)
        }
        GameMode::EclipseFog
        | GameMode::Atomic
        | GameMode::DuckChess
        | GameMode::KungFu
        | GameMode::ProtocolRun => find_custom_move(rules, side, cfg),
    }
}

fn find_custom_move(
    rules: &dyn RuleSet,
    side: Side,
    cfg: EngineConfig,
) -> Result<SearchResult, String> {
    let view = rules.view_for(side);

    if view.awaiting_duck_placement {
        let mut best_sq: Option<(Coord, i32)> = None;
        let enemy_king = view
            .squares
            .iter()
            .find(|s| s.piece.is_some_and(|p| p.side != side && p.kind == PieceKind::King))
            .map(|s| s.coord);

        for sq in &view.squares {
            if sq.piece.is_some() || sq.has_duck {
                continue;
            }
            let mut score = 0i32;
            let enemy_att = if side == Side::White {
                sq.black_attackers
            } else {
                sq.white_attackers
            };
            score += (enemy_att as i32) * 35;
            if (2..=5).contains(&sq.coord.file) && (2..=5).contains(&sq.coord.rank) {
                score += 20;
            }
            if let Some(ek) = enemy_king {
                let dist = (ek.file as i32 - sq.coord.file as i32).abs()
                    + (ek.rank as i32 - sq.coord.rank as i32).abs();
                if dist <= 2 {
                    score += 45;
                }
            }
            score += rand::thread_rng().gen_range(0..15);
            if best_sq.is_none_or(|(_, s)| score > s) {
                best_sq = Some((sq.coord, score));
            }
        }
        let (sq, score) = best_sq.ok_or_else(|| "Ördek için boş kare yok".to_string())?;
        return Ok(SearchResult {
            from: sq,
            to: sq,
            promotion: None,
            score_cp: score,
            depth: 1,
            nodes: 64,
        });
    }

    let moves = rules.all_legal_moves_for(side);
    if moves.is_empty() {
        return Err("Oynanabilecek yasal hamle yok".to_string());
    }

    let enemy_king = view
        .squares
        .iter()
        .find(|s| s.piece.is_some_and(|p| p.side != side && p.kind == PieceKind::King))
        .map(|s| s.coord);

    type MoveTuple = (Coord, Coord, Option<PieceKind>);
    let mut scored: Vec<(MoveTuple, i32)> = Vec::with_capacity(moves.len());

    for &(from, to, promo) in &moves {
        let mover = view.at(from).piece;
        let mover_val = mover.map(|p| p.kind.value_cp()).unwrap_or(100);
        let target = view.at(to);

        let mut score = 0i32;

        if let Some(victim) = target.piece {
            if victim.kind == PieceKind::King {
                score += 25_000;
            } else {
                score += victim.kind.value_cp() * 2 - mover_val / 3;
            }

            if rules.mode() == GameMode::Atomic {
                for df in -1i8..=1 {
                    for dr in -1i8..=1 {
                        let nf = to.file as i8 + df;
                        let nr = to.rank as i8 + dr;
                        if (0..8).contains(&nf) && (0..8).contains(&nr) {
                            let adj = Coord::new(nf as u8, nr as u8).unwrap();
                            if let Some(ap) = view.at(adj).piece {
                                if ap.kind == PieceKind::King && ap.side != side {
                                    score += 25_000;
                                } else if ap.kind != PieceKind::Pawn {
                                    let sign = if ap.side == side { -1 } else { 1 };
                                    score += sign * ap.kind.value_cp();
                                }
                            }
                        }
                    }
                }
            }
        }

        let (my_att, opp_att) = if side == Side::White {
            (target.white_attackers, target.black_attackers)
        } else {
            (target.black_attackers, target.white_attackers)
        };
        if opp_att > 0 && my_att == 0 && target.piece.is_none() {
            score -= mover_val / 2;
        }

        // Center & advancement preference shaped by personality
        let center_bonus = 8 - ((to.file as i32 * 2 - 7).abs() + (to.rank as i32 * 2 - 7).abs());
        score += center_bonus * 3;

        if let Some(ek) = enemy_king {
            let d_before = (ek.file as i32 - from.file as i32).abs()
                + (ek.rank as i32 - from.rank as i32).abs();
            let d_after =
                (ek.file as i32 - to.file as i32).abs() + (ek.rank as i32 - to.rank as i32).abs();
            if d_after < d_before {
                score += match cfg.personality {
                    AiPersonality::Aggressive => 28,
                    AiPersonality::Chaotic => 18,
                    AiPersonality::Solid => 10,
                };
            }
        }

        if promo.is_some() {
            score += 800;
        }

        let jitter = match cfg.difficulty {
            AiDifficulty::Level1 => rand::thread_rng().gen_range(0..95),
            AiDifficulty::Level2 => rand::thread_rng().gen_range(0..40),
            AiDifficulty::Level3 => rand::thread_rng().gen_range(0..18),
            AiDifficulty::Level4 => rand::thread_rng().gen_range(0..8),
        };
        score += jitter;
        scored.push(((from, to, promo), score));
    }

    scored.sort_by_key(|item| std::cmp::Reverse(item.1));
    let ((from, to, promotion), best_score) = scored[0];
    Ok(SearchResult {
        from,
        to,
        promotion,
        score_cp: if side == Side::White {
            best_score
        } else {
            -best_score
        },
        depth: 1,
        nodes: scored.len() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use termate_core::{AtomicRuleSet, DuckRuleSet, EclipseRuleSet, KungFuRuleSet, ProtocolRuleSet};

    #[test]
    fn custom_ai_produces_legal_moves_for_all_custom_modes() {
        let cfg = EngineConfig {
            personality: AiPersonality::Aggressive,
            difficulty: AiDifficulty::Level2,
            mode: GameMode::EclipseFog,
        };

        let mut eclipse = EclipseRuleSet::new();
        let m = find_move_for_rules(&eclipse, Side::White, cfg).unwrap();
        eclipse.apply_move(m.from, m.to, m.promotion).unwrap();

        let mut atomic = AtomicRuleSet::new();
        let m = find_move_for_rules(&atomic, Side::White, cfg).unwrap();
        atomic.apply_move(m.from, m.to, m.promotion).unwrap();

        let mut duck = DuckRuleSet::new();
        let m1 = find_move_for_rules(&duck, Side::White, cfg).unwrap();
        duck.apply_move(m1.from, m1.to, m1.promotion).unwrap();
        let m2 = find_move_for_rules(&duck, Side::White, cfg).unwrap();
        duck.apply_move(m2.from, m2.to, m2.promotion).unwrap();
        assert_eq!(duck.turn(), Side::Black);

        let mut kungfu = KungFuRuleSet::new(None);
        let m = find_move_for_rules(&kungfu, Side::Black, cfg).unwrap();
        kungfu.apply_move(m.from, m.to, m.promotion).unwrap();

        let mut proto = ProtocolRuleSet::new();
        let m = find_move_for_rules(&proto, Side::White, cfg).unwrap();
        proto.apply_move(m.from, m.to, m.promotion).unwrap();
    }
}
