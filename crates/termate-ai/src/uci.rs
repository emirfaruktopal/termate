use crate::personality::AiDifficulty;
use crate::search::{EngineConfig, SearchResult};
use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess, Color, File, Move, Position, Rank, Role, Square};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use termate_core::{king_castle_dest, Coord, GameMode, PieceKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StockfishStrength {
    pub limit_strength: bool,
    pub elo: Option<u16>,
    pub skill_level: Option<u8>,
    pub movetime_ms: u64,
}

/// Maps `termate` AI difficulty presets to Stockfish UCI strength options.
pub fn strength_for_difficulty(diff: AiDifficulty) -> StockfishStrength {
    match diff {
        AiDifficulty::Level1 => StockfishStrength {
            limit_strength: false,
            elo: None,
            skill_level: Some(1),
            movetime_ms: 150,
        },
        AiDifficulty::Level2 => StockfishStrength {
            limit_strength: true,
            elo: Some(1500),
            skill_level: None,
            movetime_ms: 300,
        },
        AiDifficulty::Level3 => StockfishStrength {
            limit_strength: true,
            elo: Some(2200),
            skill_level: None,
            movetime_ms: 600,
        },
        AiDifficulty::Level4 => StockfishStrength {
            limit_strength: false,
            elo: None,
            skill_level: Some(20),
            movetime_ms: 1000,
        },
    }
}

pub fn stockfish_install_hint() -> &'static str {
    if cfg!(windows) {
        "winget install Stockfish.Stockfish veya :stockfish <yol>"
    } else if cfg!(target_os = "macos") {
        "brew install stockfish veya :stockfish <yol>"
    } else {
        "apt install stockfish / pacman -S stockfish veya :stockfish <yol>"
    }
}

fn find_in_path(binary: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(binary);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn resolve_explicit_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let as_path = PathBuf::from(trimmed);
    if as_path.is_file() {
        return Some(as_path);
    }
    if !trimmed.contains('/') && !trimmed.contains('\\') {
        if let Some(found) = find_in_path(trimmed) {
            return Some(found);
        }
        #[cfg(windows)]
        if !trimmed.to_ascii_lowercase().ends_with(".exe") {
            if let Some(found) = find_in_path(&format!("{trimmed}.exe")) {
                return Some(found);
            }
        }
    }
    None
}

/// Auto-detects a local Stockfish binary from config, env, `PATH`, or common install locations.
pub fn detect_stockfish_path(configured: Option<&str>) -> Option<PathBuf> {
    if let Some(cfg_path) = configured.and_then(resolve_explicit_path) {
        return Some(cfg_path);
    }
    if let Ok(env_path) = env::var("TERMATE_STOCKFISH_PATH") {
        if let Some(found) = resolve_explicit_path(&env_path) {
            return Some(found);
        }
    }

    let bin_name = if cfg!(windows) {
        "stockfish.exe"
    } else {
        "stockfish"
    };
    if let Some(found) = find_in_path(bin_name) {
        return Some(found);
    }

    let mut fallbacks: Vec<PathBuf> = Vec::new();
    #[cfg(not(windows))]
    {
        fallbacks.extend([
            PathBuf::from("/usr/games/stockfish"),
            PathBuf::from("/usr/bin/stockfish"),
            PathBuf::from("/usr/local/bin/stockfish"),
            PathBuf::from("/opt/homebrew/bin/stockfish"),
        ]);
        if let Ok(home) = env::var("HOME") {
            let h = PathBuf::from(home);
            fallbacks.push(h.join(".local/bin/stockfish"));
            fallbacks.push(h.join(".local/share/termate/engines/stockfish"));
        }
    }
    #[cfg(windows)]
    {
        if let Ok(local_app) = env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local_app);
            fallbacks.push(base.join("termate\\bin\\stockfish.exe"));
            fallbacks.push(base.join("termate\\engines\\stockfish.exe"));
        }
        fallbacks.push(PathBuf::from(r"C:\Program Files\Stockfish\stockfish.exe"));
    }

    fallbacks
        .into_iter()
        .find(|p| fs::metadata(p).is_ok_and(|m| m.is_file()))
}

struct ChildGuard(Option<Child>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub(crate) struct ParsedUciMove {
    from: Square,
    to: Square,
    promotion: Option<Role>,
}

pub(crate) fn parse_uci_move(uci: &str) -> Option<ParsedUciMove> {
    let bytes = uci.trim().as_bytes();
    if bytes.len() < 4 || bytes.len() > 5 {
        return None;
    }
    let from = parse_square(&bytes[0..2])?;
    let to = parse_square(&bytes[2..4])?;
    let promotion = if bytes.len() == 5 {
        Some(match bytes[4].to_ascii_lowercase() {
            b'q' => Role::Queen,
            b'r' => Role::Rook,
            b'b' => Role::Bishop,
            b'n' => Role::Knight,
            _ => return None,
        })
    } else {
        None
    };
    Some(ParsedUciMove {
        from,
        to,
        promotion,
    })
}

fn parse_square(b: &[u8]) -> Option<Square> {
    if b.len() != 2 {
        return None;
    }
    let file = match b[0].to_ascii_lowercase() {
        b'a'..=b'h' => File::new((b[0].to_ascii_lowercase() - b'a') as u32),
        _ => return None,
    };
    let rank = match b[1] {
        b'1'..=b'8' => Rank::new((b[1] - b'1') as u32),
        _ => return None,
    };
    Some(Square::from_coords(file, rank))
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UciInfoUpdate {
    pub depth: Option<u8>,
    pub nodes: Option<u64>,
    pub score_cp: Option<i32>,
}

pub(crate) fn parse_info_line(line: &str) -> Option<UciInfoUpdate> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.first().copied() != Some("info") {
        return None;
    }
    let mut update = UciInfoUpdate::default();
    let mut multipv: Option<u32> = None;
    let mut i = 1;
    while i < tokens.len() {
        match tokens[i] {
            "multipv" => {
                if let Some(v) = tokens.get(i + 1).and_then(|s| s.parse::<u32>().ok()) {
                    multipv = Some(v);
                }
                i += 2;
            }
            "depth" => {
                if let Some(d) = tokens.get(i + 1).and_then(|s| s.parse::<u8>().ok()) {
                    update.depth = Some(d);
                }
                i += 2;
            }
            "nodes" => {
                if let Some(n) = tokens.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    update.nodes = Some(n);
                }
                i += 2;
            }
            "score" => {
                let kind = tokens.get(i + 1).copied();
                let val = tokens.get(i + 2).and_then(|s| s.parse::<i32>().ok());
                match (kind, val) {
                    (Some("cp"), Some(cp)) => update.score_cp = Some(cp),
                    (Some("mate"), Some(m)) => {
                        let cp = if m >= 0 {
                            30_000 - m * 10
                        } else {
                            -30_000 - m * 10
                        };
                        update.score_cp = Some(cp);
                    }
                    _ => {}
                }
                i += 3;
            }
            _ => i += 1,
        }
    }
    if multipv.is_some_and(|pv| pv != 1) {
        return None;
    }
    Some(update)
}

pub(crate) fn parse_elo_bounds(line: &str) -> Option<(u16, u16)> {
    if !line.starts_with("option name UCI_Elo ") {
        return None;
    }
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let mut min_elo = None;
    let mut max_elo = None;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i] {
            "min" => {
                min_elo = tokens.get(i + 1).and_then(|s| s.parse::<u16>().ok());
                i += 2;
            }
            "max" => {
                max_elo = tokens.get(i + 1).and_then(|s| s.parse::<u16>().ok());
                i += 2;
            }
            _ => i += 1,
        }
    }
    match (min_elo, max_elo) {
        (Some(lo), Some(hi)) if lo <= hi => Some((lo, hi)),
        _ => None,
    }
}

fn spawn_uci_process(path: &Path) -> Result<(ChildGuard, std::process::ChildStdin, Receiver<String>), String> {
    let mut child = Command::new(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Stockfish başlatılamadı ({}): {e}", path.display()))?;

    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Stockfish stdin açılamadı".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Stockfish stdout açılamadı".to_string())?;

    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    Ok((ChildGuard(Some(child)), stdin, rx))
}

fn send_line(stdin: &mut std::process::ChildStdin, cmd: &str) -> Result<(), String> {
    writeln!(stdin, "{cmd}").and_then(|_| stdin.flush()).map_err(|e| {
        format!("Stockfish komut hatası ('{cmd}'): {e}")
    })
}

fn recv_until(
    rx: &Receiver<String>,
    timeout: Duration,
    mut on_line: impl FnMut(&str) -> bool,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("Stockfish yanıt zaman aşımına uğradı".to_string());
        }
        match rx.recv_timeout(remaining) {
            Ok(line) => {
                if on_line(&line) {
                    return Ok(());
                }
            }
            Err(_) => return Err("Stockfish beklenmedik şekilde kapandı veya zaman aşımına uğradı".to_string()),
        }
    }
}

fn parse_option_name(line: &str) -> Option<String> {
    let rest = line.strip_prefix("option name ")?;
    let name = rest.split(" type ").next()?.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

/// External UCI Stockfish chess engine wrapper.
pub struct StockfishEngine;

impl StockfishEngine {
    /// Verifies that `path` speaks UCI and returns its `id name` banner.
    pub fn probe(path: &Path) -> Result<String, String> {
        let (_guard, mut stdin, rx) = spawn_uci_process(path)?;
        send_line(&mut stdin, "uci")?;
        let mut engine_name = String::from("Stockfish UCI");
        recv_until(&rx, Duration::from_secs(3), |line| {
            if let Some(name) = line.strip_prefix("id name ") {
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    engine_name = trimmed.to_string();
                }
            }
            line.trim() == "uciok"
        })?;
        let _ = send_line(&mut stdin, "quit");
        Ok(engine_name)
    }

    /// Searches for the best move for the side to move in `fen_str` using Stockfish UCI.
    pub fn find_best_move(path: &Path, fen_str: &str, cfg: EngineConfig) -> Result<SearchResult, String> {
        let fen: Fen = fen_str
            .parse()
            .map_err(|e| format!("Geçersiz FEN '{fen_str}': {e}"))?;
        let cm = match cfg.mode {
            GameMode::Chess960 => CastlingMode::Chess960,
            _ => CastlingMode::Standard,
        };
        let pos: Chess = fen
            .into_position(cm)
            .map_err(|e| format!("Geçersiz pozisyon: {e}"))?;
        let legal = pos.legal_moves();
        if legal.is_empty() {
            return Err("Yasal hamle kalmadı".to_string());
        }

        let (_guard, mut stdin, rx) = spawn_uci_process(path)?;
        send_line(&mut stdin, "uci")?;

        let mut options = HashSet::new();
        let mut elo_bounds: (u16, u16) = (1320, 3190);
        recv_until(&rx, Duration::from_secs(4), |line| {
            if let Some(name) = parse_option_name(line) {
                options.insert(name);
            }
            if let Some(bounds) = parse_elo_bounds(line) {
                elo_bounds = bounds;
            }
            line.trim() == "uciok"
        })?;

        if options.contains("Threads") {
            send_line(&mut stdin, "setoption name Threads value 1")?;
        }
        if options.contains("Hash") {
            send_line(&mut stdin, "setoption name Hash value 32")?;
        }
        if options.contains("UCI_Chess960") {
            let val = if cfg.mode == GameMode::Chess960 {
                "true"
            } else {
                "false"
            };
            send_line(&mut stdin, &format!("setoption name UCI_Chess960 value {val}"))?;
        }

        let strength = strength_for_difficulty(cfg.difficulty);
        if options.contains("UCI_LimitStrength") {
            let limit_val = if strength.limit_strength { "true" } else { "false" };
            send_line(
                &mut stdin,
                &format!("setoption name UCI_LimitStrength value {limit_val}"),
            )?;
        }
        if let Some(elo) = strength.elo {
            if options.contains("UCI_Elo") {
                let clamped = elo.clamp(elo_bounds.0, elo_bounds.1);
                send_line(&mut stdin, &format!("setoption name UCI_Elo value {clamped}"))?;
            }
        }
        if let Some(skill) = strength.skill_level {
            if options.contains("Skill Level") {
                send_line(&mut stdin, &format!("setoption name Skill Level value {skill}"))?;
            }
        }

        send_line(&mut stdin, "isready")?;
        recv_until(&rx, Duration::from_secs(4), |line| line.trim() == "readyok")?;

        send_line(&mut stdin, "ucinewgame")?;
        send_line(&mut stdin, &format!("position fen {fen_str}"))?;
        send_line(&mut stdin, &format!("go movetime {}", strength.movetime_ms))?;

        let mut depth = 1u8;
        let mut nodes = 0u64;
        let mut stm_score_cp = 0i32;
        let mut bestmove_token: Option<String> = None;

        recv_until(
            &rx,
            Duration::from_millis(strength.movetime_ms + 5_000),
            |line| {
                let trimmed = line.trim();
                if let Some(info) = parse_info_line(trimmed) {
                    if let Some(d) = info.depth {
                        depth = d;
                    }
                    if let Some(n) = info.nodes {
                        nodes = n;
                    }
                    if let Some(cp) = info.score_cp {
                        stm_score_cp = cp;
                    }
                } else if let Some(rest) = trimmed.strip_prefix("bestmove ") {
                    bestmove_token = rest.split_whitespace().next().map(ToString::to_string);
                    return true;
                }
                false
            },
        )?;
        let _ = send_line(&mut stdin, "quit");

        let token = bestmove_token.ok_or_else(|| "Stockfish bestmove döndürmedi".to_string())?;
        if token == "(none)" {
            return Err("Stockfish hamle bulamadı (none)".to_string());
        }
        let parsed =
            parse_uci_move(&token).ok_or_else(|| format!("Geçersiz Stockfish hamlesi: {token}"))?;

        let matched = legal
            .into_iter()
            .find(|mv| match *mv {
                Move::Castle { king, rook } => {
                    king == parsed.from
                        && (parsed.to == rook
                            || (parsed.to == king_castle_dest(king, rook) && parsed.to != king))
                }
                _ => {
                    mv.from() == Some(parsed.from)
                        && mv.to() == parsed.to
                        && mv.promotion() == parsed.promotion
                }
            })
            .ok_or_else(|| format!("Stockfish yasal olmayan hamle üretti: {token}"))?;

        let from = Coord::from_shakmaty(matched.from().ok_or("Beklenmeyen drop hamlesi")?);
        let to = match matched {
            Move::Castle { king, rook } => match cfg.mode {
                GameMode::Chess960 => Coord::from_shakmaty(rook),
                _ => Coord::from_shakmaty(king_castle_dest(king, rook)),
            },
            _ => Coord::from_shakmaty(matched.to()),
        };
        let promotion = matched.promotion().map(PieceKind::from_shakmaty);

        // Convert side-to-move score to White's perspective for display.
        let score_cp = if pos.turn() == Color::White {
            stm_score_cp
        } else {
            -stm_score_cp
        };

        Ok(SearchResult {
            from,
            to,
            promotion,
            score_cp,
            depth,
            nodes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::personality::AiPersonality;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parses_uci_moves_and_promotions() {
        let m1 = parse_uci_move("e2e4").unwrap();
        assert_eq!(m1.from, Square::E2);
        assert_eq!(m1.to, Square::E4);
        assert_eq!(m1.promotion, None);

        let m2 = parse_uci_move("a7a8q").unwrap();
        assert_eq!(m2.from, Square::A7);
        assert_eq!(m2.to, Square::A8);
        assert_eq!(m2.promotion, Some(Role::Queen));

        assert!(parse_uci_move("invalid").is_none());
    }

    #[test]
    fn parses_info_cp_and_mate_scores() {
        let info = parse_info_line("info depth 16 seldepth 22 multipv 1 score cp 78 nodes 123456 nps 500000 pv e2e4")
            .unwrap();
        assert_eq!(info.depth, Some(16));
        assert_eq!(info.nodes, Some(123_456));
        assert_eq!(info.score_cp, Some(78));

        // Secondary multipv lines are ignored so they don't overwrite the primary eval.
        assert!(parse_info_line("info depth 16 multipv 2 score cp -200 pv d2d4").is_none());

        let mate_in_2 = parse_info_line("info depth 10 score mate 2 nodes 400 pv h5f7").unwrap();
        assert_eq!(mate_in_2.score_cp, Some(29_980));

        let mated_in_1 = parse_info_line("info depth 8 score mate -1 nodes 200 pv e1d1").unwrap();
        assert_eq!(mated_in_1.score_cp, Some(-29_990));
    }

    #[test]
    fn maps_difficulty_to_stockfish_uci_options() {
        let l1 = strength_for_difficulty(AiDifficulty::Level1);
        assert!(!l1.limit_strength);
        assert_eq!(l1.skill_level, Some(1));

        let l2 = strength_for_difficulty(AiDifficulty::Level2);
        assert!(l2.limit_strength);
        assert_eq!(l2.elo, Some(1500));

        let l3 = strength_for_difficulty(AiDifficulty::Level3);
        assert!(l3.limit_strength);
        assert_eq!(l3.elo, Some(2200));

        let l4 = strength_for_difficulty(AiDifficulty::Level4);
        assert!(!l4.limit_strength);
        assert_eq!(l4.skill_level, Some(20));

        assert_eq!(
            parse_elo_bounds("option name UCI_Elo type spin default 1320 min 1320 max 3190"),
            Some((1320, 3190))
        );
    }

    #[cfg(unix)]
    #[test]
    fn mock_uci_engine_probe_and_find_best_move_end_to_end() {
        use std::os::unix::fs::PermissionsExt;

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = env::temp_dir().join(format!("termate-uci-mock-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(dir.clone());

        let script_path = dir.join("mock-stockfish");
        let script = r#"#!/usr/bin/env sh
while IFS= read -r line; do
  case "$line" in
    uci)
      echo "id name Mock Stockfish 17"
      echo "option name Threads type spin default 1 min 1 max 512"
      echo "option name Hash type spin default 16 min 1 max 33554432"
      echo "option name UCI_LimitStrength type check default false"
      echo "option name UCI_Elo type spin default 1320 min 1320 max 3190"
      echo "option name Skill Level type spin default 20 min 0 max 20"
      echo "option name UCI_Chess960 type check default false"
      echo "uciok"
      ;;
    isready)
      echo "readyok"
      ;;
    go*)
      echo "info depth 14 nodes 9876 score cp 45 pv e7e5"
      if [ "$TERMATE_MOCK_TURN" = "w" ]; then
        echo "bestmove e2e4"
      else
        echo "bestmove e7e5"
      fi
      ;;
    quit)
      exit 0
      ;;
  esac
done
"#;
        fs::write(&script_path, script).unwrap();
        let mut perms = fs::metadata(&script_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script_path, perms).unwrap();

        let banner = StockfishEngine::probe(&script_path).unwrap();
        assert_eq!(banner, "Mock Stockfish 17");

        let cfg = EngineConfig {
            personality: AiPersonality::Solid,
            difficulty: AiDifficulty::Level3,
            mode: GameMode::Classic,
        };
        // Black to move after 1. e4: stm score +45 should invert to -45 (White's perspective).
        let black_fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
        let res = StockfishEngine::find_best_move(&script_path, black_fen, cfg).unwrap();
        assert_eq!(res.from, Coord::from_algebraic("e7").unwrap());
        assert_eq!(res.to, Coord::from_algebraic("e5").unwrap());
        assert_eq!(res.depth, 14);
        assert_eq!(res.nodes, 9876);
        assert_eq!(res.score_cp, -45);
    }
}
