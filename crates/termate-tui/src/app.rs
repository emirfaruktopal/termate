use crate::config::{AppConfig, EvalBarSetting, MAX_AI_MOVE_DELAY_MS};
use crate::effects::EffectsEngine;
use crate::pieces::PieceStyle;
use crate::theme::{Theme, THEMES};
use termate_ai::{
    detect_stockfish_path, evaluate_fen, find_move_for_rules, stockfish_install_hint, AiDifficulty,
    AiEngine, AiEngineKind, AiPersonality, EngineConfig, SearchResult, StockfishEngine,
};
use termate_audio::{AudioEngine, SoundKind};
use termate_core::{
    builtin_gm_games, export_animated_svg, export_asciinema_cast, export_pgn, AtomicRuleSet,
    BlindfoldRuleSet, Commentator, Coord, DuckRuleSet, EclipseRuleSet, GameMode, GameOutcome,
    GuessSession, KungFuRuleSet, PieceKind, PlayedMove, PlaystyleStats, ProtocolRuleSet,
    PuzzleSession, RuleSet, Side, StandardRuleSet, Visibility,
};
use termate_net::{P2pCommand, P2pEvent};
use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Playing,
    PromotionModal,
    ProtocolDraftModal,
    DnaModal,
    GuessGm,
    PuzzleRush,
    BossKey,
}

#[derive(Debug, Clone)]
pub struct WrapStatus {
    pub cmd_label: String,
    pub started_at: Instant,
    pub last_line: String,
    pub finished_code: Option<i32>,
    pub finished_secs: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpponentKind {
    Ai,
    LocalTwoPlayer,
    P2pPlayer,
    P2pSpectator,
}

#[derive(Debug, Clone)]
pub struct MenuConfig {
    pub selected_row: usize,
    pub mode: GameMode,
    pub opponent: OpponentKind,
    pub engine_kind: AiEngineKind,
    pub player_side: Side,
    pub personality: AiPersonality,
    pub difficulty: AiDifficulty,
    pub piece_style: PieceStyle,
    pub theme_idx: usize,
}

impl Default for MenuConfig {
    fn default() -> Self {
        Self {
            selected_row: 0,
            mode: GameMode::Classic,
            opponent: OpponentKind::Ai,
            engine_kind: AiEngineKind::Builtin,
            player_side: Side::White,
            personality: AiPersonality::Aggressive,
            difficulty: AiDifficulty::Level2,
            piece_style: PieceStyle::HalfBlock,
            theme_idx: 0,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct HitLayout {
    pub board_grid: Rect,
    pub cell_w: u16,
    pub cell_h: u16,
    pub menu_rows: Vec<(usize, Rect)>,
    pub promo_buttons: Vec<(PieceKind, Rect)>,
    pub protocol_cards: Vec<(usize, Rect)>,
}

impl HitLayout {
    /// Maps terminal `(col, row)` mouse coordinates to a board `Coord`.
    pub fn square_at(&self, col: u16, row: u16, flipped: bool) -> Option<Coord> {
        if self.cell_w == 0 || self.cell_h == 0 {
            return None;
        }
        let g = self.board_grid;
        if col < g.x || row < g.y || col >= g.x + self.cell_w * 8 || row >= g.y + self.cell_h * 8 {
            return None;
        }
        let vx = (col - g.x) / self.cell_w;
        let vy = (row - g.y) / self.cell_h;
        if vx >= 8 || vy >= 8 {
            return None;
        }
        let file = if flipped { 7 - vx as u8 } else { vx as u8 };
        let rank = if flipped { vy as u8 } else { 7 - vy as u8 };
        Coord::new(file, rank)
    }

    /// Returns the exact screen `Rect` for a board coordinate.
    pub fn rect_of(&self, coord: Coord, flipped: bool) -> Rect {
        if self.cell_w == 0 || self.cell_h == 0 {
            return Rect::default();
        }
        let vx = if flipped { 7 - coord.file } else { coord.file } as u16;
        let vy = if flipped { coord.rank } else { 7 - coord.rank } as u16;
        Rect::new(
            self.board_grid.x + vx * self.cell_w,
            self.board_grid.y + vy * self.cell_h,
            self.cell_w,
            self.cell_h,
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PendingPromotion {
    pub from: Coord,
    pub to: Coord,
    pub selected_idx: usize,
}

pub const PROMO_CHOICES: [PieceKind; 4] = [
    PieceKind::Queen,
    PieceKind::Rook,
    PieceKind::Bishop,
    PieceKind::Knight,
];

/// Internal actions processed by the TEA state machine.
#[derive(Debug)]
pub enum Action {
    Tick,
    Key(KeyEvent),
    Mouse(MouseEvent),
    AiMoveReady {
        gen_id: u64,
        result: Result<SearchResult, String>,
        fallback_notice: Option<String>,
    },
    WrapLine(String),
    WrapFinished(i32),
    Net(P2pEvent),
    UpdateAvailable(String),
    UpdateFinished(Result<String, String>),
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingAiKind {
    VariantMove,
    DuckPlacement,
}

#[derive(Debug, Clone, Copy)]
pub struct PendingVariantAi {
    pub gen_id: u64,
    pub due_at: Instant,
    pub kind: PendingAiKind,
}

pub struct GameSession {
    pub rules: Box<dyn RuleSet>,
    pub opponent: OpponentKind,
    pub engine_kind: AiEngineKind,
    pub player_side: Side,
    pub personality: AiPersonality,
    pub difficulty: AiDifficulty,
    pub cursor: Coord,
    pub selected: Option<Coord>,
    pub legal_targets: Vec<Coord>,
    pub planned_marks: Vec<Coord>,
    pub flipped: bool,
    pub show_heatmap: bool,
    pub eval_cp: i32,
    /// Per-game override for the evaluation bar (`None` = use config/policy).
    pub eval_bar_override: Option<bool>,
    pub ai_thinking: bool,
    pub pending_ai: Option<PendingVariantAi>,
    pub game_gen: u64,
    pub review_ply: Option<usize>,
    pub command_mode: bool,
    pub command_buf: String,
    pub status_msg: String,
    pub pending_promo: Option<PendingPromotion>,
    pub last_ai_nodes: Option<(u8, u64)>,
    pub p2p_tx: Option<mpsc::UnboundedSender<P2pCommand>>,
    pub p2p_ticket: Option<String>,
    pub p2p_spectators: usize,
    pub p2p_last_chat: Option<String>,
}

impl GameSession {
    pub fn from_menu(cfg: &MenuConfig, game_gen: u64) -> Self {
        let effective_side = if cfg.mode == GameMode::ProtocolRun {
            Side::White
        } else {
            cfg.player_side
        };
        let effective_opp = if cfg.mode == GameMode::ProtocolRun {
            OpponentKind::Ai
        } else {
            cfg.opponent
        };

        let rules: Box<dyn RuleSet> = match cfg.mode {
            GameMode::Classic => Box::new(StandardRuleSet::new_classic()),
            GameMode::Chess960 => Box::new(StandardRuleSet::new_chess960(None)),
            GameMode::EclipseFog => Box::new(EclipseRuleSet::new()),
            GameMode::Atomic => Box::new(AtomicRuleSet::new()),
            GameMode::DuckChess => Box::new(DuckRuleSet::new()),
            GameMode::KungFu => Box::new(KungFuRuleSet::new(
                if effective_opp == OpponentKind::Ai {
                    Some(effective_side)
                } else {
                    None
                },
            )),
            GameMode::ProtocolRun => Box::new(ProtocolRuleSet::new()),
            GameMode::Blindfold => Box::new(BlindfoldRuleSet::new()),
        };

        let flipped = effective_opp == OpponentKind::Ai && effective_side == Side::Black;
        let cursor = if flipped {
            Coord::new(4, 6).unwrap()
        } else {
            Coord::new(4, 1).unwrap()
        };
        let status_msg = format!(
            "{} | {} — Space/Tıkla: Taş seç, Sağ Tık: İşaret, a: Asist, ':' komut",
            cfg.mode.short_label(),
            if effective_opp == OpponentKind::Ai {
                if cfg.engine_kind == AiEngineKind::Stockfish
                    && matches!(
                        cfg.mode,
                        GameMode::Classic | GameMode::Chess960 | GameMode::Blindfold
                    )
                {
                    "Stockfish"
                } else {
                    cfg.personality.short_label()
                }
            } else {
                "Local 2P"
            }
        );

        Self {
            rules,
            opponent: effective_opp,
            engine_kind: cfg.engine_kind,
            player_side: effective_side,
            personality: cfg.personality,
            difficulty: cfg.difficulty,
            cursor,
            selected: None,
            legal_targets: Vec::new(),
            planned_marks: Vec::new(),
            flipped,
            show_heatmap: false,
            eval_cp: 0,
            eval_bar_override: None,
            ai_thinking: false,
            pending_ai: None,
            game_gen,
            review_ply: None,
            command_mode: false,
            command_buf: String::new(),
            status_msg,
            pending_promo: None,
            last_ai_nodes: None,
            p2p_tx: None,
            p2p_ticket: None,
            p2p_spectators: 0,
            p2p_last_chat: None,
        }
    }

    pub fn is_p2p(&self) -> bool {
        matches!(
            self.opponent,
            OpponentKind::P2pPlayer | OpponentKind::P2pSpectator
        )
    }

    pub fn is_waiting_for_remote(&self) -> bool {
        match self.opponent {
            OpponentKind::P2pSpectator => true,
            OpponentKind::P2pPlayer => {
                !self.rules.outcome().is_over() && self.rules.turn() != self.player_side
            }
            _ => false,
        }
    }

    pub fn is_ai_turn(&self) -> bool {
        self.rules.mode() != GameMode::KungFu
            && self.opponent == OpponentKind::Ai
            && !self.rules.outcome().is_over()
            && self.rules.turn() != self.player_side
            && self.review_ply.is_none()
    }

    pub fn uses_stockfish(&self) -> bool {
        self.opponent == OpponentKind::Ai
            && self.engine_kind == AiEngineKind::Stockfish
            && matches!(
                self.rules.mode(),
                GameMode::Classic | GameMode::Chess960 | GameMode::Blindfold
            )
    }

    pub fn active_ai_label(&self) -> &'static str {
        if self.uses_stockfish() {
            "Stockfish"
        } else {
            self.personality.short_label()
        }
    }

    /// Whether a meaningful centipawn evaluation exists for this mode.
    ///
    /// Hidden-information variants (Eclipse, Blindfold) and non-standard rules
    /// (Atomic, Duck, Kung-Fu, Protocol) must never surface a standard eval:
    /// it would leak hidden pieces or show a heuristic score as if it were cp.
    pub fn eval_supported(&self) -> bool {
        matches!(self.rules.mode(), GameMode::Classic | GameMode::Chess960)
    }

    /// Fair-play default used by `eval_bar = "auto"`.
    pub fn eval_default_visible(&self) -> bool {
        matches!(
            self.opponent,
            OpponentKind::Ai | OpponentKind::P2pSpectator
        )
    }

    /// True while the current mode hides board information from the player.
    ///
    /// Eclipse hides from the first move; Blindfold once pieces are masked
    /// (after ply 4). Game-over reveals everything again.
    pub fn hides_private_info(&self) -> bool {
        if self.rules.outcome().is_over() {
            return false;
        }
        match self.rules.mode() {
            GameMode::EclipseFog => true,
            GameMode::Blindfold => self.rules.history().len() >= 4,
            _ => false,
        }
    }

    /// Exports embed the full move list, so they are blocked while info is hidden.
    pub fn exports_allowed(&self) -> bool {
        !self.hides_private_info()
    }

    pub fn viewer_side(&self) -> Side {
        match self.rules.mode() {
            GameMode::EclipseFog => {
                if matches!(
                    self.opponent,
                    OpponentKind::Ai | OpponentKind::P2pPlayer
                ) {
                    self.player_side
                } else {
                    self.rules.turn()
                }
            }
            _ => {
                if self.flipped {
                    Side::Black
                } else {
                    Side::White
                }
            }
        }
    }
}

pub struct App {
    pub screen: Screen,
    pub return_screen: Screen,
    pub menu: MenuConfig,
    pub game: GameSession,
    pub piece_style: PieceStyle,
    pub theme_idx: usize,
    pub config: AppConfig,
    pub stats: PlaystyleStats,
    pub commentator: Commentator,
    pub assist_enabled: bool,
    pub guess: Option<GuessSession>,
    pub guess_idx: usize,
    pub guess_cursor: Coord,
    pub guess_selected: Option<Coord>,
    pub guess_targets: Vec<Coord>,
    pub puzzle: PuzzleSession,
    pub puzzle_cursor: Coord,
    pub puzzle_selected: Option<Coord>,
    pub puzzle_targets: Vec<Coord>,
    pub wrap: Option<WrapStatus>,
    pub effects: EffectsEngine,
    pub audio: AudioEngine,
    pub hit: HitLayout,
    pub tick_count: u64,
    pub should_quit: bool,
    pub last_area: Rect,
    pub available_update: Option<String>,
    pub update_in_progress: bool,
    pub update_notice: Option<String>,
    pub stockfish_detected: Option<PathBuf>,
    action_tx: Option<mpsc::UnboundedSender<Action>>,
    next_gen_id: u64,
}

impl App {
    pub fn new(action_tx: Option<mpsc::UnboundedSender<Action>>) -> Self {
        let config = if cfg!(test) {
            AppConfig::default()
        } else {
            AppConfig::load()
        };
        let stats = if cfg!(test) {
            PlaystyleStats::default()
        } else {
            AppConfig::stats_path()
                .map(|p| PlaystyleStats::load_from(&p))
                .unwrap_or_default()
        };
        let stockfish_detected = if cfg!(test) {
            None
        } else {
            detect_stockfish_path(config.stockfish_path.as_deref())
        };

        let menu = MenuConfig {
            theme_idx: config.theme_idx % THEMES.len(),
            piece_style: config.parsed_piece_style(),
            engine_kind: config.parsed_ai_engine(),
            ..Default::default()
        };

        let game = GameSession::from_menu(&menu, 1);
        let commentator = Commentator {
            enabled: config.commentator_enabled,
            ..Commentator::default()
        };
        Self {
            screen: Screen::Menu,
            return_screen: Screen::Menu,
            piece_style: menu.piece_style,
            theme_idx: menu.theme_idx,
            assist_enabled: config.assist_enabled,
            audio: AudioEngine::new(cfg!(test) || config.muted),
            config,
            stats,
            commentator,
            guess: None,
            guess_idx: 0,
            guess_cursor: Coord::new(4, 1).unwrap(),
            guess_selected: None,
            guess_targets: Vec::new(),
            puzzle: PuzzleSession::new(),
            puzzle_cursor: Coord::new(4, 1).unwrap(),
            puzzle_selected: None,
            puzzle_targets: Vec::new(),
            wrap: None,
            menu,
            game,
            effects: EffectsEngine::new(),
            hit: HitLayout::default(),
            tick_count: 0,
            should_quit: false,
            last_area: Rect::default(),
            available_update: None,
            update_in_progress: false,
            update_notice: None,
            stockfish_detected,
            action_tx,
            next_gen_id: 2,
        }
    }

    pub fn apply_cli_engine_overrides(&mut self, engine: Option<&str>, stockfish: Option<PathBuf>) {
        if let Some(path) = stockfish {
            let path_str = path.to_string_lossy().to_string();
            self.config.stockfish_path = Some(path_str);
            self.stockfish_detected = detect_stockfish_path(self.config.stockfish_path.as_deref());
            if engine.is_none() {
                self.menu.engine_kind = AiEngineKind::Stockfish;
                self.game.engine_kind = AiEngineKind::Stockfish;
            }
        }
        if let Some(eng) = engine {
            let kind = AiEngineKind::from_config_str(eng);
            self.menu.engine_kind = kind;
            self.game.engine_kind = kind;
        }
    }

    pub fn theme(&self) -> Theme {
        self.config.resolved_theme(self.theme_idx)
    }

    /// Resolves the effective eval-bar visibility for the current game.
    ///
    /// Hard rules come first: modes without a real centipawn evaluation never
    /// show the bar, and history review hides it instead of showing a stale score.
    pub fn eval_bar_visible(&self) -> bool {
        if !self.game.eval_supported() || self.game.review_ply.is_some() {
            return false;
        }
        if let Some(override_visible) = self.game.eval_bar_override {
            return override_visible;
        }
        match self.config.parsed_eval_bar() {
            EvalBarSetting::Always => true,
            EvalBarSetting::Never => false,
            EvalBarSetting::Auto => self.game.eval_default_visible(),
        }
    }

    fn toggle_eval_bar(&mut self) {
        if !self.game.eval_supported() {
            let reason = match self.game.rules.mode() {
                GameMode::EclipseFog | GameMode::Blindfold => {
                    "Bu modda değerlendirme çubuğu kapalı (gizli bilgi sızdırır)"
                }
                _ => "Bu varyantta standart centipawn değerlendirmesi yok",
            };
            self.game.status_msg = reason.to_string();
            return;
        }
        let next = !self.eval_bar_visible();
        self.game.eval_bar_override = Some(next);
        self.config.set_eval_bar(if next {
            EvalBarSetting::Always
        } else {
            EvalBarSetting::Never
        });
        self.persist_config();
        self.game.status_msg = if next {
            "Değerlendirme çubuğu AÇIK (e / :eval ile kapat)".to_string()
        } else {
            "Değerlendirme çubuğu KAPALI (e / :eval ile aç)".to_string()
        };
    }

    fn set_eval_bar_setting(&mut self, setting: EvalBarSetting) {
        self.config.set_eval_bar(setting);
        self.game.eval_bar_override = None;
        self.persist_config();
        self.game.status_msg = format!(
            "Değerlendirme çubuğu ayarı: {} (auto: sadece uygun modlarda)",
            setting.as_config_str()
        );
    }

    fn persist_config(&mut self) {
        if cfg!(test) {
            return;
        }
        self.config.theme_idx = self.theme_idx;
        self.config.set_piece_style(self.piece_style);
        self.config.muted = self.audio.muted;
        self.config.commentator_enabled = self.commentator.enabled;
        self.config.assist_enabled = self.assist_enabled;
        self.config.set_ai_engine(self.menu.engine_kind);
        self.config.save();
    }

    fn persist_stats(&self) {
        if cfg!(test) {
            return;
        }
        if let Some(path) = AppConfig::stats_path() {
            self.stats.save_to(&path);
        }
    }

    pub fn handle_action(&mut self, action: Action) {
        match action {
            Action::Tick => {
                self.tick_count = self.tick_count.wrapping_add(1);
                if self.screen == Screen::Playing {
                    self.game.rules.tick_ms(33);

                    if self.game.rules.mode() == GameMode::KungFu
                        && self.game.opponent == OpponentKind::Ai
                        && !self.game.rules.outcome().is_over()
                        && self.tick_count.is_multiple_of(42)
                    {
                        let cfg = EngineConfig {
                            personality: self.game.personality,
                            difficulty: self.game.difficulty,
                            mode: GameMode::KungFu,
                        };
                        let ai_side = self.game.player_side.opposite();
                        if let Ok(res) =
                            find_move_for_rules(self.game.rules.as_ref(), ai_side, cfg)
                        {
                            if let Ok(played) =
                                self.game.rules.apply_move(res.from, res.to, res.promotion)
                            {
                                self.on_move_applied(&played, ai_side);
                            }
                        }
                    }

                    if let Some(pending) = self.game.pending_ai {
                        if pending.gen_id != self.game.game_gen {
                            self.game.pending_ai = None;
                            self.game.ai_thinking = false;
                        } else if self.game.review_ply.is_none()
                            && Instant::now() >= pending.due_at
                        {
                            self.game.pending_ai = None;
                            self.game.ai_thinking = false;
                            self.execute_variant_ai(pending.kind);
                        }
                    }
                }
            }
            Action::Quit => {
                self.should_quit = true;
            }
            Action::WrapLine(line) => {
                if let Some(w) = &mut self.wrap {
                    if !line.trim().is_empty() {
                        w.last_line = line;
                    }
                }
            }
            Action::WrapFinished(code) => {
                if let Some(w) = &mut self.wrap {
                    w.finished_code = Some(code);
                    w.finished_secs = Some(w.started_at.elapsed().as_secs());
                }
                self.audio.play(if code == 0 {
                    SoundKind::Victory
                } else {
                    SoundKind::Defeat
                });
            }
            Action::Net(evt) => self.handle_net_event(evt),
            Action::Key(key) => self.handle_key(key),
            Action::Mouse(mouse) => self.handle_mouse(mouse),
            Action::AiMoveReady {
                gen_id,
                result,
                fallback_notice,
            } => {
                if gen_id != self.game.game_gen {
                    return;
                }
                self.game.ai_thinking = false;
                let mover = self.game.rules.turn();
                match result {
                    Ok(res) => {
                        self.game.last_ai_nodes = Some((res.depth, res.nodes));
                        if let Ok(played) =
                            self.game.rules.apply_move(res.from, res.to, res.promotion)
                        {
                            self.on_move_applied(&played, mover);
                            self.game.eval_cp = res.score_cp;
                            if let Some(notice) = fallback_notice {
                                self.game.status_msg = notice;
                            }
                            if self.game.rules.mode() == GameMode::DuckChess
                                && self
                                    .game
                                    .rules
                                    .view_for(self.game.viewer_side())
                                    .awaiting_duck_placement
                            {
                                self.maybe_dispatch_ai();
                            }
                        }
                    }
                    Err(e) => {
                        self.game.status_msg = format!("AI hatası: {e}");
                    }
                }
            }
            Action::UpdateAvailable(tag) => {
                if self.available_update.as_deref() != Some(tag.as_str()) {
                    self.available_update = Some(tag.clone());
                    if self.screen == Screen::Playing && !self.game.ai_thinking {
                        self.game.status_msg = format!(
                            "Yeni sürüm mevcut: {tag}! Güncellemek için :update yazın."
                        );
                    }
                }
            }
            Action::UpdateFinished(res) => {
                self.update_in_progress = false;
                match res {
                    Ok(msg) => {
                        self.available_update = None;
                        let notice = format!("{msg} Yeni sürüm için yeniden başlatın (:q).");
                        self.update_notice = Some(notice.clone());
                        self.game.status_msg = notice;
                    }
                    Err(e) => {
                        let notice = format!("Güncelleme başarısız: {e}");
                        self.update_notice = Some(notice.clone());
                        self.game.status_msg = notice;
                    }
                }
            }
        }
    }

    pub fn trigger_self_update(&mut self) {
        if self.update_in_progress {
            let msg = "Güncelleme zaten devam ediyor...".to_string();
            self.update_notice = Some(msg.clone());
            self.game.status_msg = msg;
            return;
        }
        let Some(tx) = self.action_tx.clone() else {
            self.game.status_msg = "Güncelleme arka plan kanalı hazır değil".to_string();
            return;
        };
        self.update_in_progress = true;
        let msg = "Güncelleme kontrol ediliyor ve indiriliyor...".to_string();
        self.update_notice = Some(msg.clone());
        self.game.status_msg = msg;
        tokio::task::spawn_blocking(move || {
            let res = crate::manage::perform_self_update(false);
            let _ = tx.send(Action::UpdateFinished(res));
        });
    }

    pub fn start_new_game(&mut self) {
        self.next_gen_id += 1;
        let gen_id = self.next_gen_id;
        self.piece_style = self.menu.piece_style;
        self.theme_idx = self.menu.theme_idx;
        self.game = GameSession::from_menu(&self.menu, gen_id);
        self.commentator = Commentator {
            enabled: self.config.commentator_enabled,
            ..Commentator::default()
        };
        self.screen = Screen::Playing;
        self.effects.on_screen_transition(self.last_area);
        self.persist_config();
        self.maybe_dispatch_ai();
    }

    pub fn open_guess_gm(&mut self, custom_pgn: Option<(&str, &str)>) {
        let session = match custom_pgn {
            Some((title, text)) => match GuessSession::from_pgn_str(title, text) {
                Ok(s) => s,
                Err(_) => {
                    let games = builtin_gm_games();
                    GuessSession::new(games[self.guess_idx % games.len()].clone())
                }
            },
            None => {
                let games = builtin_gm_games();
                GuessSession::new(games[self.guess_idx % games.len()].clone())
            }
        };
        self.guess = Some(session);
        self.guess_selected = None;
        self.guess_targets.clear();
        self.screen = Screen::GuessGm;
        self.effects.on_screen_transition(self.last_area);
    }

    pub fn open_puzzle_rush(&mut self, wrap_cmd: Option<String>) {
        self.puzzle.load_index(0);
        self.puzzle_selected = None;
        self.puzzle_targets.clear();
        if let Some(cmd_label) = wrap_cmd {
            self.wrap = Some(WrapStatus {
                cmd_label,
                started_at: Instant::now(),
                last_line: "Başlatılıyor...".to_string(),
                finished_code: None,
                finished_secs: None,
            });
        }
        self.screen = Screen::PuzzleRush;
        self.effects.on_screen_transition(self.last_area);
    }

    pub fn start_p2p_session(
        &mut self,
        mode: GameMode,
        assigned_side: Option<Side>,
        ticket: String,
        cmd_tx: mpsc::UnboundedSender<P2pCommand>,
        history_uci: Vec<String>,
        is_host: bool,
    ) {
        self.next_gen_id += 1;
        let opponent = match assigned_side {
            Some(_) => OpponentKind::P2pPlayer,
            None => OpponentKind::P2pSpectator,
        };
        let player_side = assigned_side.unwrap_or(Side::White);
        let mut cfg = self.menu.clone();
        cfg.mode = mode;
        cfg.opponent = opponent;
        cfg.player_side = player_side;

        let mut session = GameSession::from_menu(&cfg, self.next_gen_id);
        for uci in &history_uci {
            let _ = session.rules.apply_san_or_uci(uci);
        }
        session.flipped = assigned_side == Some(Side::Black);
        session.p2p_tx = Some(cmd_tx);
        session.p2p_ticket = Some(ticket.clone());
        session.status_msg = if is_host {
            let short = &ticket[..22.min(ticket.len())];
            format!("P2P Oda Kuruldu! Bilet: {short}... (tam bilet: /tmp/termate_ticket.txt)")
        } else if opponent == OpponentKind::P2pSpectator {
            "P2P İzleyici modunda bağlanıldı (:say ile sohbet)".to_string()
        } else {
            format!("P2P Maça bağlanıldı! Tarafın: {player_side} (:say ile sohbet)")
        };

        self.game = session;
        self.refresh_eval();
        self.screen = Screen::Playing;
        self.effects.on_screen_transition(self.last_area);
    }

    fn handle_net_event(&mut self, evt: P2pEvent) {
        match evt {
            P2pEvent::PeerConnected {
                is_spectator,
                spectators,
            } => {
                self.game.p2p_spectators = spectators;
                self.audio.play(SoundKind::CardPick);
                self.game.status_msg = if is_spectator {
                    format!("Yeni izleyici katıldı (Toplam izleyici: {spectators})")
                } else {
                    "Rakip P2P bağlandı! Maç başlıyor.".to_string()
                };
            }
            P2pEvent::MoveReceived {
                from,
                to,
                promotion,
            } => {
                let mover = self.game.rules.turn();
                if let Ok(played) = self.game.rules.apply_move(from, to, promotion) {
                    self.on_move_applied(&played, mover);
                }
            }
            P2pEvent::ResignReceived { loser } => {
                self.game.rules.resign(loser);
                self.game.status_msg = self.game.rules.outcome().summary();
            }
            P2pEvent::ChatReceived { sender, text } => {
                let line = format!("{sender}: {text}");
                self.game.p2p_last_chat = Some(line.clone());
                self.game.status_msg = format!("💬 {line}");
                self.audio.play(SoundKind::CardPick);
            }
            P2pEvent::Status(s) => {
                self.game.status_msg = s;
            }
        }
    }

    fn toggle_boss_key(&mut self) {
        if self.screen == Screen::BossKey {
            self.screen = self.return_screen;
        } else {
            self.return_screen = self.screen;
            self.screen = Screen::BossKey;
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('b') {
            self.toggle_boss_key();
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        match self.screen {
            Screen::BossKey => {
                if key.code == KeyCode::Esc {
                    self.toggle_boss_key();
                }
            }
            Screen::Menu => self.handle_menu_key(key),
            Screen::PromotionModal => self.handle_promo_key(key),
            Screen::ProtocolDraftModal => self.handle_protocol_key(key),
            Screen::DnaModal => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('D')) {
                    self.screen = self.return_screen;
                }
            }
            Screen::GuessGm => self.handle_guess_key(key),
            Screen::PuzzleRush => self.handle_puzzle_key(key),
            Screen::Playing => self.handle_playing_key(key),
        }
    }

    fn handle_menu_key(&mut self, key: KeyEvent) {
        const TOTAL_ROWS: usize = 8;
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Up | KeyCode::Char('k') => {
                self.menu.selected_row = (self.menu.selected_row + TOTAL_ROWS - 1) % TOTAL_ROWS;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.menu.selected_row = (self.menu.selected_row + 1) % TOTAL_ROWS;
            }
            KeyCode::Left | KeyCode::Char('h') => self.cycle_menu_option(-1),
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char(' ') => self.cycle_menu_option(1),
            KeyCode::Enter => {
                if self.menu.selected_row == 7 {
                    self.start_new_game();
                } else {
                    self.cycle_menu_option(1);
                }
            }
            KeyCode::Char('s') | KeyCode::Char('S') => self.start_new_game(),
            KeyCode::Char('g') | KeyCode::Char('G') => self.open_guess_gm(None),
            KeyCode::Char('p') | KeyCode::Char('P') => self.open_puzzle_rush(None),
            KeyCode::Char('d') | KeyCode::Char('D') => {
                self.return_screen = Screen::Menu;
                self.screen = Screen::DnaModal;
            }
            KeyCode::Char('u') | KeyCode::Char('U') => self.trigger_self_update(),
            _ => {}
        }
    }

    fn cycle_menu_option(&mut self, dir: i32) {
        match self.menu.selected_row {
            0 => {
                let all = GameMode::all();
                let idx = all.iter().position(|&m| m == self.menu.mode).unwrap_or(0);
                let next = (idx as i32 + dir).rem_euclid(all.len() as i32) as usize;
                self.menu.mode = all[next];
            }
            1 => {
                let idx = match (self.menu.opponent, self.menu.engine_kind) {
                    (OpponentKind::Ai, AiEngineKind::Builtin) => 0,
                    (OpponentKind::Ai, AiEngineKind::Stockfish) => 1,
                    _ => 2,
                };
                match (idx + dir).rem_euclid(3) {
                    0 => {
                        self.menu.opponent = OpponentKind::Ai;
                        self.menu.engine_kind = AiEngineKind::Builtin;
                    }
                    1 => {
                        self.menu.opponent = OpponentKind::Ai;
                        self.menu.engine_kind = AiEngineKind::Stockfish;
                        if self.stockfish_detected.is_none() && !cfg!(test) {
                            self.stockfish_detected =
                                detect_stockfish_path(self.config.stockfish_path.as_deref());
                        }
                    }
                    _ => {
                        self.menu.opponent = OpponentKind::LocalTwoPlayer;
                    }
                }
            }
            2 => {
                self.menu.player_side = self.menu.player_side.opposite();
            }
            3 => {
                let all = AiPersonality::all();
                let idx = all
                    .iter()
                    .position(|&p| p == self.menu.personality)
                    .unwrap_or(0);
                let next = (idx as i32 + dir).rem_euclid(all.len() as i32) as usize;
                self.menu.personality = all[next];
            }
            4 => {
                let all = AiDifficulty::all();
                let idx = all
                    .iter()
                    .position(|&d| d == self.menu.difficulty)
                    .unwrap_or(0);
                let next = (idx as i32 + dir).rem_euclid(all.len() as i32) as usize;
                self.menu.difficulty = all[next];
            }
            5 => {
                let all = PieceStyle::all();
                let idx = all
                    .iter()
                    .position(|&s| s == self.menu.piece_style)
                    .unwrap_or(0);
                let next = (idx as i32 + dir).rem_euclid(all.len() as i32) as usize;
                self.menu.piece_style = all[next];
                self.piece_style = self.menu.piece_style;
            }
            6 => {
                let next =
                    (self.menu.theme_idx as i32 + dir).rem_euclid(THEMES.len() as i32) as usize;
                self.menu.theme_idx = next;
                self.theme_idx = next;
            }
            7 => self.start_new_game(),
            _ => {}
        }
    }

    fn handle_guess_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') | KeyCode::Char('m') | KeyCode::Esc => {
                self.screen = Screen::Menu;
                self.effects.on_screen_transition(self.last_area);
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                self.guess_idx = (self.guess_idx + 1) % builtin_gm_games().len();
                self.open_guess_gm(None);
            }
            KeyCode::Tab => {
                if let Some(g) = &mut self.guess {
                    g.skip_move();
                    self.guess_selected = None;
                    self.guess_targets.clear();
                }
            }
            KeyCode::Left | KeyCode::Char('h') => {
                let nf = self.guess_cursor.file.saturating_sub(1);
                self.guess_cursor = Coord::new(nf, self.guess_cursor.rank).unwrap();
            }
            KeyCode::Right | KeyCode::Char('l') => {
                let nf = (self.guess_cursor.file + 1).min(7);
                self.guess_cursor = Coord::new(nf, self.guess_cursor.rank).unwrap();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                let nr = (self.guess_cursor.rank + 1).min(7);
                self.guess_cursor = Coord::new(self.guess_cursor.file, nr).unwrap();
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let nr = self.guess_cursor.rank.saturating_sub(1);
                self.guess_cursor = Coord::new(self.guess_cursor.file, nr).unwrap();
            }
            KeyCode::Char(' ') | KeyCode::Enter => {
                self.activate_guess_square(self.guess_cursor);
            }
            _ => {}
        }
    }

    fn activate_guess_square(&mut self, coord: Coord) {
        let Some(g) = &mut self.guess else {
            return;
        };
        if let Some(from) = self.guess_selected {
            if from == coord {
                self.guess_selected = None;
                self.guess_targets.clear();
                return;
            }
            if self.guess_targets.contains(&coord) {
                let promo = if g.rules.needs_promotion(from, coord) {
                    Some(PieceKind::Queen)
                } else {
                    None
                };
                if g.submit_guess(from, coord, promo).is_ok() {
                    self.audio.play(SoundKind::CardPick);
                    self.guess_selected = None;
                    self.guess_targets.clear();
                    return;
                }
            }
        }
        let targets = g.rules.legal_targets_from(coord);
        if !targets.is_empty() {
            self.guess_selected = Some(coord);
            self.guess_targets = targets;
        } else {
            self.guess_selected = None;
            self.guess_targets.clear();
        }
    }

    fn handle_puzzle_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => {
                if self.wrap.is_some() {
                    self.should_quit = true;
                } else {
                    self.screen = Screen::Menu;
                    self.effects.on_screen_transition(self.last_area);
                }
            }
            KeyCode::Char('m') | KeyCode::Esc => {
                self.screen = Screen::Menu;
                self.effects.on_screen_transition(self.last_area);
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                self.puzzle.next_puzzle();
                self.puzzle_selected = None;
                self.puzzle_targets.clear();
            }
            KeyCode::Char('i') | KeyCode::Char('I') => {
                self.puzzle.show_hint = !self.puzzle.show_hint;
            }
            KeyCode::Left | KeyCode::Char('h') => {
                let nf = self.puzzle_cursor.file.saturating_sub(1);
                self.puzzle_cursor = Coord::new(nf, self.puzzle_cursor.rank).unwrap();
            }
            KeyCode::Right | KeyCode::Char('l') => {
                let nf = (self.puzzle_cursor.file + 1).min(7);
                self.puzzle_cursor = Coord::new(nf, self.puzzle_cursor.rank).unwrap();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                let nr = (self.puzzle_cursor.rank + 1).min(7);
                self.puzzle_cursor = Coord::new(self.puzzle_cursor.file, nr).unwrap();
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let nr = self.puzzle_cursor.rank.saturating_sub(1);
                self.puzzle_cursor = Coord::new(self.puzzle_cursor.file, nr).unwrap();
            }
            KeyCode::Char(' ') | KeyCode::Enter => {
                self.activate_puzzle_square(self.puzzle_cursor);
            }
            _ => {}
        }
    }

    fn activate_puzzle_square(&mut self, coord: Coord) {
        if let Some(from) = self.puzzle_selected {
            if from == coord {
                self.puzzle_selected = None;
                self.puzzle_targets.clear();
                return;
            }
            if self.puzzle_targets.contains(&coord) {
                let promo = if self.puzzle.rules.needs_promotion(from, coord) {
                    Some(PieceKind::Queen)
                } else {
                    None
                };
                match self.puzzle.try_move(from, coord, promo) {
                    Ok(solved) => {
                        self.puzzle_selected = None;
                        self.puzzle_targets.clear();
                        if solved {
                            self.audio.play(SoundKind::Victory);
                            self.stats.puzzles_solved += 1;
                            self.persist_stats();
                        } else {
                            self.audio.play(SoundKind::CardPick);
                        }
                        return;
                    }
                    Err(e) => {
                        self.puzzle.feedback = e;
                    }
                }
            }
        }
        let targets = self.puzzle.rules.legal_targets_from(coord);
        if !targets.is_empty() {
            self.puzzle_selected = Some(coord);
            self.puzzle_targets = targets;
        } else {
            self.puzzle_selected = None;
            self.puzzle_targets.clear();
        }
    }

    fn handle_protocol_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('1') => self.pick_protocol(0),
            KeyCode::Char('2') => self.pick_protocol(1),
            KeyCode::Char('3') => self.pick_protocol(2),
            _ => {}
        }
    }

    fn pick_protocol(&mut self, idx: usize) {
        match self.game.rules.choose_protocol(idx) {
            Ok(msg) => {
                self.audio.play(SoundKind::CardPick);
                self.screen = Screen::Playing;
                self.game.selected = None;
                self.game.legal_targets.clear();
                self.game.status_msg = msg;
                self.effects.on_screen_transition(self.last_area);
            }
            Err(e) => {
                self.game.status_msg = e;
            }
        }
    }

    fn handle_promo_key(&mut self, key: KeyEvent) {
        let Some(mut promo) = self.game.pending_promo else {
            self.screen = Screen::Playing;
            return;
        };
        match key.code {
            KeyCode::Esc => {
                self.game.pending_promo = None;
                self.screen = Screen::Playing;
            }
            KeyCode::Left | KeyCode::Char('h') => {
                promo.selected_idx = (promo.selected_idx + 3) % 4;
                self.game.pending_promo = Some(promo);
            }
            KeyCode::Right | KeyCode::Char('l') => {
                promo.selected_idx = (promo.selected_idx + 1) % 4;
                self.game.pending_promo = Some(promo);
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                let kind = PROMO_CHOICES[promo.selected_idx];
                self.finish_promotion(kind);
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => self.finish_promotion(PieceKind::Queen),
            KeyCode::Char('r') | KeyCode::Char('R') => self.finish_promotion(PieceKind::Rook),
            KeyCode::Char('b') | KeyCode::Char('B') => self.finish_promotion(PieceKind::Bishop),
            KeyCode::Char('n') | KeyCode::Char('N') => self.finish_promotion(PieceKind::Knight),
            _ => {}
        }
    }

    fn finish_promotion(&mut self, kind: PieceKind) {
        if let Some(promo) = self.game.pending_promo.take() {
            self.screen = Screen::Playing;
            let mover = self.game.rules.turn();
            match self.game.rules.apply_move(promo.from, promo.to, Some(kind)) {
                Ok(played) => {
                    self.game.selected = None;
                    self.game.legal_targets.clear();
                    if let Some(tx) = &self.game.p2p_tx {
                        let _ = tx.send(P2pCommand::SendMove {
                            from: played.from,
                            to: played.to,
                            promotion: Some(kind),
                            uci: played.uci.clone(),
                        });
                    }
                    self.on_move_applied(&played, mover);
                    self.maybe_dispatch_ai();
                }
                Err(e) => {
                    self.game.status_msg = e;
                }
            }
        }
    }

    fn handle_playing_key(&mut self, key: KeyEvent) {
        if self.game.command_mode {
            match key.code {
                KeyCode::Esc => {
                    self.game.command_mode = false;
                    self.game.command_buf.clear();
                }
                KeyCode::Backspace => {
                    self.game.command_buf.pop();
                }
                KeyCode::Enter => {
                    let cmd = self.game.command_buf.trim().to_string();
                    self.game.command_mode = false;
                    self.game.command_buf.clear();
                    self.execute_command(&cmd);
                }
                KeyCode::Char(c) if self.game.command_buf.len() < 40 => {
                    self.game.command_buf.push(c);
                }
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Char(':') => {
                self.game.command_mode = true;
                self.game.command_buf.clear();
            }
            KeyCode::Char('q') | KeyCode::Char('m') | KeyCode::Char('M') => {
                self.screen = Screen::Menu;
                self.effects.on_screen_transition(self.last_area);
            }
            KeyCode::Char('f') => {
                self.game.flipped = !self.game.flipped;
            }
            KeyCode::Char('s') => {
                let muted = self.audio.toggle_mute();
                self.persist_config();
                self.game.status_msg = if muted {
                    "Ses efektleri KAPALI".into()
                } else {
                    "Ses efektleri AÇIK".into()
                };
            }
            KeyCode::Char('a') => {
                self.assist_enabled = !self.assist_enabled;
                self.persist_config();
                self.game.status_msg = if self.assist_enabled {
                    "Tehdit Asistanı AÇIK".into()
                } else {
                    "Tehdit Asistanı KAPALI".into()
                };
            }
            KeyCode::Char('c') => {
                self.commentator.enabled = !self.commentator.enabled;
                self.persist_config();
                self.game.status_msg = if self.commentator.enabled {
                    "Canlı Spiker AÇIK".into()
                } else {
                    "Canlı Spiker KAPALI".into()
                };
            }
            KeyCode::Char('D') => {
                self.return_screen = Screen::Playing;
                self.screen = Screen::DnaModal;
            }
            KeyCode::Char('v') => {
                if self.game.rules.trigger_peek() {
                    self.audio.play(SoundKind::CardPick);
                    self.game.status_msg = "PEEK! 1.5 saniyeliğine tahta açıldı".into();
                }
            }
            KeyCode::Char('H') | KeyCode::Char('x') => {
                self.game.show_heatmap = !self.game.show_heatmap;
                self.game.status_msg = if self.game.show_heatmap {
                    "Taktik Isı Haritası AÇIK (Yeşil: Beyaz kontrol, Kırmızı: Siyah)".into()
                } else {
                    "Taktik Isı Haritası KAPALI".into()
                };
            }
            KeyCode::Char('e') => self.toggle_eval_bar(),
            KeyCode::Char('p') => {
                self.piece_style = self.piece_style.next();
                self.persist_config();
                self.game.status_msg = format!("Taş stili: {}", self.piece_style.label());
            }
            KeyCode::Char('t') => {
                self.theme_idx = (self.theme_idx + 1) % THEMES.len();
                self.persist_config();
                self.game.status_msg = format!("Tema: {}", self.theme().name);
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                self.start_new_game();
            }
            KeyCode::Char('u') => self.perform_undo(),
            KeyCode::Char('[') => self.scrub_history(-1),
            KeyCode::Char(']') => self.scrub_history(1),
            KeyCode::Esc => {
                if self.game.review_ply.is_some() {
                    self.game.review_ply = None;
                    self.game.status_msg = "Canlı pozisyona dönüldü".into();
                } else {
                    self.game.selected = None;
                    self.game.legal_targets.clear();
                    self.game.planned_marks.clear();
                }
            }
            KeyCode::Left | KeyCode::Char('h') => self.move_cursor(-1, 0),
            KeyCode::Right | KeyCode::Char('l') => self.move_cursor(1, 0),
            KeyCode::Up | KeyCode::Char('k') => self.move_cursor(0, 1),
            KeyCode::Down | KeyCode::Char('j') => self.move_cursor(0, -1),
            KeyCode::Char(' ') | KeyCode::Enter => {
                if let Some(ply) = self.game.review_ply {
                    if self.game.rules.branch_from_ply(ply) {
                        self.game.review_ply = None;
                        self.game.selected = None;
                        self.game.legal_targets.clear();
                        self.cancel_pending_ai();
                        self.refresh_eval();
                        self.game.status_msg =
                            format!("Zaman çizgisi {ply}. hamleden dallandırıldı!");
                        self.maybe_dispatch_ai();
                    }
                } else {
                    self.activate_square(self.game.cursor);
                }
            }
            _ => {}
        }
    }

    fn move_cursor(&mut self, dx: i8, dy: i8) {
        let step_x = if self.game.flipped { -dx } else { dx };
        let step_y = if self.game.flipped { -dy } else { dy };
        let nf = (self.game.cursor.file as i8 + step_x).clamp(0, 7) as u8;
        let nr = (self.game.cursor.rank as i8 + step_y).clamp(0, 7) as u8;
        self.game.cursor = Coord::new(nf, nr).unwrap();
        self.update_assist_hint();
    }

    fn update_assist_hint(&mut self) {
        if !self.assist_enabled || self.game.selected.is_none() {
            return;
        }
        if self.game.hides_private_info() {
            self.game.status_msg =
                "Asist: gizli bilgi modunda tehdit verisi yok".to_string();
            return;
        }
        let target = self.game.cursor;
        if !self.game.legal_targets.contains(&target) {
            return;
        }
        let view = self.game.rules.view_for(self.game.viewer_side());
        let sq = view.at(target);
        let turn = self.game.rules.turn();
        let (def, att) = if turn == Side::White {
            (sq.white_attackers, sq.black_attackers)
        } else {
            (sq.black_attackers, sq.white_attackers)
        };
        let verdict = if att > def {
            "RİSKLİ!"
        } else if att == 0 {
            "GÜVENLİ"
        } else {
            "KORUMALI"
        };
        self.game.status_msg = format!(
            "Asist [{target}]: {att} rakip tehdit, {def} kendi savunma — {verdict}"
        );
    }

    fn scrub_history(&mut self, delta: i32) {
        let total = self.game.rules.history().len();
        if total == 0 {
            return;
        }
        let current = self.game.review_ply.unwrap_or(total);
        let next = (current as i32 + delta).clamp(0, total as i32) as usize;
        if next == total {
            self.game.review_ply = None;
            self.game.status_msg = "Canlı pozisyon".into();
        } else {
            self.game.review_ply = Some(next);
            self.game.selected = None;
            self.game.legal_targets.clear();
            self.game.status_msg = format!(
                "Zaman Yolculuğu: {next}/{total}. hamle — Enter: Buradan devam et, Esc: Canlıya dön"
            );
        }
    }

    fn perform_undo(&mut self) {
        if self.game.is_p2p() {
            self.game.status_msg = "P2P maçlarda geri alma kapalı".into();
            return;
        }
        if self.game.review_ply.is_some() {
            self.game.review_ply = None;
        }
        let steps = if self.game.opponent == OpponentKind::Ai
            && self.game.rules.turn() == self.game.player_side
            && self.game.rules.history().len() >= 2
        {
            2
        } else {
            1
        };
        let mut undone = 0;
        for _ in 0..steps {
            if self.game.rules.undo() {
                undone += 1;
            }
        }
        if undone > 0 {
            self.cancel_pending_ai();
            self.game.selected = None;
            self.game.legal_targets.clear();
            self.refresh_eval();
            self.game.status_msg = format!("{undone} hamle geri alındı");
        }
    }

    fn execute_command(&mut self, raw: &str) {
        if raw.is_empty() {
            return;
        }
        match raw.to_ascii_lowercase().as_str() {
            "q" | "quit" | "exit" => self.should_quit = true,
            "menu" => {
                self.screen = Screen::Menu;
                self.effects.on_screen_transition(self.last_area);
            }
            "new" | "rematch" => self.start_new_game(),
            "flip" => self.game.flipped = !self.game.flipped,
            "heatmap" | "heat" => self.game.show_heatmap = !self.game.show_heatmap,
            "undo" => self.perform_undo(),
            "boss" => self.toggle_boss_key(),
            "mute" => {
                self.audio.toggle_mute();
                self.persist_config();
            }
            "assist" => {
                self.assist_enabled = !self.assist_enabled;
                self.persist_config();
            }
            "eval" | "evalbar" => self.toggle_eval_bar(),
            cmd if cmd.starts_with("eval ") => {
                let arg = cmd.split_once(' ').map(|(_, r)| r.trim()).unwrap_or_default();
                let setting = match arg {
                    "on" | "always" | "acik" | "açık" => Some(EvalBarSetting::Always),
                    "off" | "never" | "kapali" | "kapalı" => Some(EvalBarSetting::Never),
                    "auto" | "otomatik" => Some(EvalBarSetting::Auto),
                    _ => None,
                };
                match setting {
                    Some(setting) => self.set_eval_bar_setting(setting),
                    None => {
                        self.game.status_msg =
                            "Kullanım: :eval (aç/kapa) | :eval on|off|auto".to_string();
                    }
                }
            }
            "roast" | "spiker" => {
                self.commentator.enabled = !self.commentator.enabled;
                self.persist_config();
            }
            "dna" => {
                self.return_screen = Screen::Playing;
                self.screen = Screen::DnaModal;
            }
            "guess" => self.open_guess_gm(None),
            "puzzle" => self.open_puzzle_rush(None),
            "export" | "export svg" | "export cast" | "export pgn" => {
                self.export_current_match(raw);
            }
            "peek" => {
                self.game.rules.trigger_peek();
            }
            "style" => {
                self.piece_style = self.piece_style.next();
                self.persist_config();
            }
            "theme" => {
                self.theme_idx = (self.theme_idx + 1) % THEMES.len();
                self.persist_config();
            }
            "delay" => {
                self.game.status_msg = format!(
                    "AI gecikmesi: {}ms (değiştirmek için :delay <ms>, kapatmak için :delay 0)",
                    self.config.ai_move_delay_ms
                );
            }
            cmd if cmd.starts_with("delay ") => {
                let raw_val = cmd["delay ".len()..].trim();
                match raw_val.parse::<u64>() {
                    Ok(raw_ms) => {
                        let clamped = raw_ms.min(MAX_AI_MOVE_DELAY_MS);
                        self.config.ai_move_delay_ms = clamped;
                        self.persist_config();
                        self.game.status_msg = if clamped == 0 {
                            "AI gecikmesi kapatıldı (0ms)".to_string()
                        } else {
                            format!("AI gecikmesi {clamped}ms olarak ayarlandı")
                        };
                    }
                    Err(_) => {
                        self.game.status_msg =
                            "Geçersiz gecikme değeri. Örnek: :delay 650 veya :delay 0".to_string();
                    }
                }
            }
            "update" | "upgrade" | "guncelle" | "güncelle" => self.trigger_self_update(),
            "uninstall" | "kaldir" | "kaldır" => {
                self.game.status_msg =
                    "Kaldırmak için oyundan çıkıp terminalde 'termate uninstall' (verilerle: --purge) çalıştırın."
                        .to_string();
            }
            "engine" | "motor" => {
                let sf_info = match &self.stockfish_detected {
                    Some(p) => format!("hazır ({})", p.display()),
                    None => format!("kurulu değil ({})", stockfish_install_hint()),
                };
                self.game.status_msg = format!(
                    "Aktif motor: {} | Stockfish: {sf_info} — :engine stockfish|builtin",
                    self.game.engine_kind.label()
                );
            }
            cmd if cmd.starts_with("engine ") || cmd.starts_with("motor ") => {
                let arg = cmd
                    .split_once(' ')
                    .map(|(_, r)| r.trim())
                    .unwrap_or_default();
                let kind = match arg {
                    "stockfish" | "sf" | "uci" => Some(AiEngineKind::Stockfish),
                    "builtin" | "rust" | "ai" => Some(AiEngineKind::Builtin),
                    _ => None,
                };
                match kind {
                    Some(k) => {
                        self.menu.engine_kind = k;
                        self.game.engine_kind = k;
                        if k == AiEngineKind::Stockfish && self.stockfish_detected.is_none() && !cfg!(test) {
                            self.stockfish_detected =
                                detect_stockfish_path(self.config.stockfish_path.as_deref());
                        }
                        self.persist_config();
                        if k == AiEngineKind::Stockfish && self.stockfish_detected.is_none() {
                            self.game.status_msg = format!(
                                "Motor Stockfish seçildi (ikili dosya bulunamadı: {}; şimdilik Dahili AI çalışır)",
                                stockfish_install_hint()
                            );
                        } else if k == AiEngineKind::Stockfish
                            && !matches!(
                                self.game.rules.mode(),
                                GameMode::Classic | GameMode::Chess960 | GameMode::Blindfold
                            )
                        {
                            self.game.status_msg =
                                "Motor Stockfish seçildi (özel varyantlarda Dahili AI kullanılır)"
                                    .to_string();
                        } else {
                            self.game.status_msg =
                                format!("Motor değiştirildi: {}", k.label());
                        }
                    }
                    None => {
                        self.game.status_msg =
                            "Kullanım: :engine stockfish | :engine builtin".to_string();
                    }
                }
            }
            cmd if cmd.starts_with("stockfish ") => {
                let raw_path = raw[10..].trim();
                if raw_path.is_empty() {
                    self.game.status_msg = "Kullanım: :stockfish /yol/stockfish".to_string();
                    return;
                }
                match detect_stockfish_path(Some(raw_path)) {
                    Some(resolved) => match StockfishEngine::probe(&resolved) {
                        Ok(banner) => {
                            self.config.stockfish_path =
                                Some(resolved.to_string_lossy().to_string());
                            self.stockfish_detected = Some(resolved);
                            self.menu.engine_kind = AiEngineKind::Stockfish;
                            self.game.engine_kind = AiEngineKind::Stockfish;
                            self.persist_config();
                            self.game.status_msg = format!("Stockfish bağlandı: {banner}");
                        }
                        Err(e) => {
                            self.game.status_msg = format!("Stockfish doğrulanamadı: {e}");
                        }
                    },
                    None => {
                        self.game.status_msg = format!("Stockfish dosyası bulunamadı: {raw_path}");
                    }
                }
            }
            "resign" => {
                let loser = if self.game.opponent == OpponentKind::P2pPlayer {
                    self.game.player_side
                } else {
                    self.game.rules.turn()
                };
                self.game.rules.resign(loser);
                self.cancel_pending_ai();
                if let Some(tx) = &self.game.p2p_tx {
                    let _ = tx.send(P2pCommand::SendResign { loser });
                }
                self.game.status_msg = self.game.rules.outcome().summary();
            }
            cmd if cmd.starts_with("say ") => {
                let msg = raw[4..].trim().to_string();
                if !msg.is_empty() {
                    if let Some(tx) = &self.game.p2p_tx {
                        let sender = match self.game.opponent {
                            OpponentKind::P2pSpectator => "İzleyici".to_string(),
                            _ => format!("{}", self.game.player_side),
                        };
                        let _ = tx.send(P2pCommand::SendChat {
                            sender: sender.clone(),
                            text: msg.clone(),
                        });
                        self.game.p2p_last_chat = Some(format!("{sender}: {msg}"));
                        self.game.status_msg = format!("💬 Gönderildi: {msg}");
                    } else {
                        self.game.status_msg = "Sohbet sadece P2P maçlarda aktif".into();
                    }
                }
            }
            _ => {
                if self.game.review_ply.is_some() {
                    self.game.status_msg =
                        "İnceleme modunda hamle yapılamaz (Enter ile dallan veya Esc ile çık)"
                            .into();
                    return;
                }
                if self.game.is_waiting_for_remote() {
                    self.game.status_msg = "P2P: Rakip hamlesi bekleniyor...".into();
                    return;
                }
                if self.game.ai_thinking || self.game.is_ai_turn() {
                    self.game.status_msg = "AI hamlesini düşünüyor...".into();
                    return;
                }
                let mover = self.game.rules.turn();
                match self.game.rules.apply_san_or_uci(raw) {
                    Ok(played) => {
                        self.game.selected = None;
                        self.game.legal_targets.clear();
                        if let Some(tx) = &self.game.p2p_tx {
                            let _ = tx.send(P2pCommand::SendMove {
                                from: played.from,
                                to: played.to,
                                promotion: None,
                                uci: played.uci.clone(),
                            });
                        }
                        self.on_move_applied(&played, mover);
                        self.maybe_dispatch_ai();
                    }
                    Err(e) => {
                        self.game.status_msg = e;
                    }
                }
            }
        }
    }

    fn activate_square(&mut self, coord: Coord) {
        if self.game.rules.outcome().is_over() {
            return;
        }
        if self.game.is_waiting_for_remote() {
            self.game.status_msg = "P2P: Rakip hamlesi bekleniyor...".into();
            return;
        }
        if self.game.ai_thinking || self.game.is_ai_turn() {
            self.game.status_msg = "AI hamlesini düşünüyor...".into();
            return;
        }

        let view = self.game.rules.view_for(self.game.viewer_side());
        if view.awaiting_duck_placement {
            match self.game.rules.apply_move(coord, coord, None) {
                Ok(_) => {
                    self.audio.play(SoundKind::Duck);
                    self.commentator.react_to_duck(&coord.to_algebraic());
                    if let Some(tx) = &self.game.p2p_tx {
                        let _ = tx.send(P2pCommand::SendMove {
                            from: coord,
                            to: coord,
                            promotion: None,
                            uci: format!("{coord}{coord}"),
                        });
                    }
                    self.game.selected = None;
                    self.game.legal_targets.clear();
                    self.game.planned_marks.clear();
                    let rect = self.hit.rect_of(coord, self.game.flipped);
                    self.effects.on_move(rect);
                    self.game.status_msg = format!("Ördek {coord} karesine kondu!");
                    self.maybe_dispatch_ai();
                }
                Err(e) => {
                    self.game.status_msg = e;
                }
            }
            return;
        }

        if let Some(from) = self.game.selected {
            if from == coord {
                self.game.selected = None;
                self.game.legal_targets.clear();
                return;
            }
            if self.game.legal_targets.contains(&coord) {
                if self.game.rules.needs_promotion(from, coord) {
                    self.game.pending_promo = Some(PendingPromotion {
                        from,
                        to: coord,
                        selected_idx: 0,
                    });
                    self.screen = Screen::PromotionModal;
                    return;
                }
                let mover = self.game.rules.turn();
                match self.game.rules.apply_move(from, coord, None) {
                    Ok(played) => {
                        self.game.selected = None;
                        self.game.legal_targets.clear();
                        self.game.planned_marks.clear();
                        if let Some(tx) = &self.game.p2p_tx {
                            let _ = tx.send(P2pCommand::SendMove {
                                from: played.from,
                                to: played.to,
                                promotion: None,
                                uci: played.uci.clone(),
                            });
                        }
                        self.on_move_applied(&played, mover);
                        self.maybe_dispatch_ai();
                        return;
                    }
                    Err(e) => {
                        self.game.status_msg = e;
                    }
                }
            }
        }

        let targets = self.game.rules.legal_targets_from(coord);
        if !targets.is_empty() {
            self.game.selected = Some(coord);
            self.game.legal_targets = targets;
        } else {
            self.game.selected = None;
            self.game.legal_targets.clear();
        }
    }

    fn handle_mouse(&mut self, mouse: MouseEvent) {
        if mouse.kind == MouseEventKind::Down(MouseButton::Right)
            && self.screen == Screen::Playing
        {
            if let Some(coord) =
                self.hit.square_at(mouse.column, mouse.row, self.game.flipped)
            {
                if let Some(pos) = self.game.planned_marks.iter().position(|&c| c == coord) {
                    self.game.planned_marks.remove(pos);
                } else {
                    self.game.planned_marks.push(coord);
                }
            }
            return;
        }

        if !matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
            return;
        }
        match self.screen {
            Screen::BossKey => {}
            Screen::DnaModal => {
                self.screen = self.return_screen;
            }
            Screen::GuessGm => {
                if let Some(coord) = self.hit.square_at(mouse.column, mouse.row, false) {
                    self.guess_cursor = coord;
                    self.activate_guess_square(coord);
                }
            }
            Screen::PuzzleRush => {
                let flipped = self.puzzle.rules.turn() == Side::Black;
                if let Some(coord) = self.hit.square_at(mouse.column, mouse.row, flipped) {
                    self.puzzle_cursor = coord;
                    self.activate_puzzle_square(coord);
                }
            }
            Screen::Menu => {
                for &(row_idx, rect) in &self.hit.menu_rows.clone() {
                    if rect_contains(rect, mouse.column, mouse.row) {
                        self.menu.selected_row = row_idx;
                        if row_idx == 7 {
                            self.start_new_game();
                        } else {
                            self.cycle_menu_option(1);
                        }
                        break;
                    }
                }
            }
            Screen::PromotionModal => {
                for &(kind, rect) in &self.hit.promo_buttons.clone() {
                    if rect_contains(rect, mouse.column, mouse.row) {
                        self.finish_promotion(kind);
                        break;
                    }
                }
            }
            Screen::ProtocolDraftModal => {
                for &(card_idx, rect) in &self.hit.protocol_cards.clone() {
                    if rect_contains(rect, mouse.column, mouse.row) {
                        self.pick_protocol(card_idx);
                        break;
                    }
                }
            }
            Screen::Playing => {
                if self.game.review_ply.is_some() {
                    return;
                }
                if let Some(coord) =
                    self.hit.square_at(mouse.column, mouse.row, self.game.flipped)
                {
                    self.game.cursor = coord;
                    self.activate_square(coord);
                }
            }
        }
    }

    fn export_current_match(&mut self, raw: &str) {
        if !self.game.exports_allowed() {
            self.game.status_msg =
                "Maç bitmeden bu modda dışa aktarma kapalı (gizli bilgi).".to_string();
            return;
        }
        let mode = self.game.rules.mode();
        let history = self.game.rules.history();
        let outcome = self.game.rules.outcome();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let kind = raw
            .split_whitespace()
            .nth(1)
            .unwrap_or("svg")
            .to_ascii_lowercase();
        let (ext, content) = match kind.as_str() {
            "cast" | "asciinema" => ("cast", export_asciinema_cast(history, mode)),
            "pgn" => ("pgn", export_pgn(history, outcome, mode)),
            _ => ("svg", export_animated_svg(history, mode)),
        };

        let filename = format!("termate_match_{ts}.{ext}");
        match std::fs::write(&filename, content) {
            Ok(_) => {
                self.game.status_msg = format!("Maç dışa aktarıldı: {filename}");
            }
            Err(e) => {
                self.game.status_msg = format!("Dışa aktarma hatası: {e}");
            }
        }
    }

    fn on_move_applied(&mut self, played: &PlayedMove, mover: Side) {
        let prev_eval = self.game.eval_cp;
        self.refresh_eval();
        let new_eval = self.game.eval_cp;

        let to_rect = self.hit.rect_of(played.to, self.game.flipped);
        let mode = self.game.rules.mode();
        let hidden = self.game.hides_private_info();
        let view = self.game.rules.view_for(self.game.viewer_side());
        // Fog/blindfold: never flash a square the player cannot see. Blindfold
        // deliberately renders an empty (not fogged) board, so visibility alone
        // is not enough there.
        let show_visual = !hidden
            || (mode == GameMode::EclipseFog
                && view.at(played.to).visibility == Visibility::Visible);

        if mode == GameMode::Atomic && played.captured.is_some() {
            if let Some(center) = self.game.rules.last_blast_center() {
                let c_rect = self.hit.rect_of(center, self.game.flipped);
                let blast_rect = Rect::new(
                    c_rect.x.saturating_sub(self.hit.cell_w),
                    c_rect.y.saturating_sub(self.hit.cell_h),
                    self.hit.cell_w * 3,
                    self.hit.cell_h * 3,
                );
                if show_visual {
                    self.effects.on_explosion(blast_rect);
                }
                self.audio.play(SoundKind::Explosion);
            }
        } else if played.captured.is_some() {
            if show_visual {
                self.effects.on_capture(to_rect);
            }
            self.audio.play(SoundKind::Capture);
        } else {
            if show_visual {
                self.effects.on_move(to_rect);
            }
            self.audio.play(SoundKind::Move);
        }

        if hidden {
            self.commentator.last_line =
                "Sis/körlük modu: spiker tahta bilgisi vermiyor.".to_string();
        } else {
            self.commentator.react_to_move(
                played,
                mover,
                mode,
                prev_eval,
                new_eval,
                view.opening_name.as_deref(),
            );
        }

        // Update PlaystyleStats for human moves
        if self.game.opponent != OpponentKind::Ai || mover == self.game.player_side {
            self.stats.total_moves += 1;
            if played.captured.is_some() {
                self.stats.captures += 1;
            }
            if played.is_check {
                self.stats.checks += 1;
            }
            if played.is_castle {
                self.stats.castles += 1;
            }
            let delta = if mover == Side::White {
                new_eval - prev_eval
            } else {
                prev_eval - new_eval
            };
            if delta >= 180 {
                self.stats.sacrifices_or_swings += 1;
            }
        }

        if !view.protocol_choices.is_empty() {
            self.audio.play(SoundKind::CardPick);
            self.screen = Screen::ProtocolDraftModal;
            self.game.status_msg = "Kat temizlendi! 1/2/3 veya tıklayarak Protokol seç!".into();
            return;
        }

        let outcome = self.game.rules.outcome();
        if outcome.is_over() {
            let player_won = matches!(
                outcome,
                GameOutcome::Checkmate(w) | GameOutcome::Resigned(w)
                    if self.game.opponent != OpponentKind::Ai || w == self.game.player_side
            );
            self.stats.games_played += 1;
            if player_won {
                self.stats.wins += 1;
            }
            self.persist_stats();

            self.audio.play(if player_won {
                SoundKind::Victory
            } else {
                SoundKind::Defeat
            });
            self.game.status_msg = format!("{} (R: Yeni Maç, [ ]: İncele, M: Menü)", outcome.summary());
        } else if hidden {
            let check = if played.is_check { " — ŞAH!" } else { "" };
            self.game.status_msg = format!(
                "Hamle yapıldı{check} — sıra: {}",
                self.game.rules.turn()
            );
        } else if played.is_check {
            if let Some(king_sq) = view.squares.iter().find(|s| s.is_check_king) {
                let k_rect = self.hit.rect_of(king_sq.coord, self.game.flipped);
                self.effects.on_check(k_rect);
            }
            self.audio.play(SoundKind::Check);
            self.game.status_msg = format!("{}. {} — ŞAH!", played.ply, played.san);
        } else if view.awaiting_duck_placement {
            self.game.status_msg =
                "Hamle tamam — Şimdi boş bir kareye Ördek (🦆) koy!".to_string();
        } else {
            self.game.status_msg = format!(
                "{}. {} ({})",
                played.ply,
                played.san,
                self.game.rules.turn()
            );
        }
    }

    fn refresh_eval(&mut self) {
        let fen = self.game.rules.current_fen();
        let mode = self.game.rules.mode();
        self.game.eval_cp = evaluate_fen(&fen, mode);
    }

    fn cancel_pending_ai(&mut self) {
        self.game.game_gen += 1;
        self.game.ai_thinking = false;
        self.game.pending_ai = None;
    }

    fn ai_delay_seed(&self) -> u64 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64)
            .unwrap_or(0);
        self.tick_count ^ self.game.game_gen.wrapping_mul(31) ^ nanos
    }

    fn schedule_variant_ai(&mut self, kind: PendingAiKind, delay: Duration, status_msg: String) {
        self.game.ai_thinking = true;
        self.game.pending_ai = Some(PendingVariantAi {
            gen_id: self.game.game_gen,
            due_at: Instant::now() + delay,
            kind,
        });
        self.game.status_msg = status_msg;
    }

    fn execute_variant_ai(&mut self, kind: PendingAiKind) {
        if !self.game.is_ai_turn() {
            return;
        }
        let cfg = EngineConfig {
            personality: self.game.personality,
            difficulty: self.game.difficulty,
            mode: self.game.rules.mode(),
        };
        let ai_side = self.game.rules.turn();

        match kind {
            PendingAiKind::VariantMove => {
                match find_move_for_rules(self.game.rules.as_ref(), ai_side, cfg) {
                    Ok(res) => {
                        self.game.last_ai_nodes = Some((res.depth, res.nodes));
                        if let Ok(played) =
                            self.game.rules.apply_move(res.from, res.to, res.promotion)
                        {
                            self.on_move_applied(&played, ai_side);
                            // Variant engines return heuristic move scores, not centipawns.
                            // Keep the static evaluation computed by `refresh_eval`.
                            if self.game.rules.mode() == GameMode::DuckChess
                                && !self.game.rules.outcome().is_over()
                                && self
                                    .game
                                    .rules
                                    .view_for(self.game.viewer_side())
                                    .awaiting_duck_placement
                            {
                                let duck_delay =
                                    compute_duck_step_delay(self.config.ai_move_delay_ms);
                                if duck_delay.is_zero() {
                                    self.execute_variant_ai(PendingAiKind::DuckPlacement);
                                } else {
                                    let msg = format!(
                                        "{} ördeği yerleştiriyor...",
                                        self.game.personality.short_label()
                                    );
                                    self.schedule_variant_ai(
                                        PendingAiKind::DuckPlacement,
                                        duck_delay,
                                        msg,
                                    );
                                }
                            }
                        }
                    }
                    Err(e) => {
                        self.game.status_msg = format!("AI hatası: {e}");
                    }
                }
            }
            PendingAiKind::DuckPlacement => {
                if self.game.rules.mode() != GameMode::DuckChess
                    || self.game.rules.outcome().is_over()
                    || !self
                        .game
                        .rules
                        .view_for(self.game.viewer_side())
                        .awaiting_duck_placement
                {
                    return;
                }
                if let Ok(duck_res) = find_move_for_rules(self.game.rules.as_ref(), ai_side, cfg) {
                    if self
                        .game
                        .rules
                        .apply_move(duck_res.from, duck_res.to, None)
                        .is_ok()
                    {
                        self.audio.play(SoundKind::Duck);
                        self.commentator.react_to_duck(&duck_res.to.to_algebraic());
                        let rect = self.hit.rect_of(duck_res.to, self.game.flipped);
                        self.effects.on_move(rect);
                        self.game.status_msg =
                            format!("AI hamlesini yaptı ve Ördeği {}'e koydu", duck_res.to);
                    }
                }
            }
        }
    }

    fn maybe_dispatch_ai(&mut self) {
        if !self.game.is_ai_turn() || self.game.ai_thinking {
            return;
        }

        let cfg = EngineConfig {
            personality: self.game.personality,
            difficulty: self.game.difficulty,
            mode: self.game.rules.mode(),
        };
        let target_delay =
            compute_target_ai_delay(self.config.ai_move_delay_ms, self.ai_delay_seed());

        if !matches!(
            cfg.mode,
            GameMode::Classic | GameMode::Chess960 | GameMode::Blindfold
        ) {
            if target_delay.is_zero() {
                self.execute_variant_ai(PendingAiKind::VariantMove);
            } else {
                let msg = format!("{} düşünüyor...", self.game.personality.short_label());
                self.schedule_variant_ai(PendingAiKind::VariantMove, target_delay, msg);
            }
            return;
        }

        let Some(tx) = self.action_tx.clone() else {
            return;
        };
        self.game.ai_thinking = true;
        let fen = self.game.rules.current_fen();
        let gen_id = self.game.game_gen;
        let use_stockfish = self.game.engine_kind == AiEngineKind::Stockfish;
        let sf_path = if use_stockfish {
            self.stockfish_detected
                .clone()
                .or_else(|| detect_stockfish_path(self.config.stockfish_path.as_deref()))
        } else {
            None
        };
        self.game.status_msg = format!("{} düşünüyor...", self.game.active_ai_label());

        tokio::spawn(async move {
            let started = Instant::now();
            let (result, fallback_notice) = match tokio::task::spawn_blocking(move || {
                if use_stockfish {
                    match sf_path {
                        Some(path) => match StockfishEngine::find_best_move(&path, &fen, cfg) {
                            Ok(res) => (Ok(res), None),
                            Err(sf_err) => (
                                AiEngine::find_best_move(&fen, cfg),
                                Some(format!("Stockfish hatası ({sf_err}) — Dahili AI kullanıldı")),
                            ),
                        },
                        None => (
                            AiEngine::find_best_move(&fen, cfg),
                            Some(format!(
                                "Stockfish bulunamadı ({}) — Dahili AI kullanılıyor",
                                stockfish_install_hint()
                            )),
                        ),
                    }
                } else {
                    (AiEngine::find_best_move(&fen, cfg), None)
                }
            })
            .await
            {
                Ok(pair) => pair,
                Err(e) => (Err(format!("AI görevi iptal edildi: {e}")), None),
            };
            let remaining = remaining_ai_delay(target_delay, started.elapsed());
            if !remaining.is_zero() {
                tokio::time::sleep(remaining).await;
            }
            let _ = tx.send(Action::AiMoveReady {
                gen_id,
                result,
                fallback_notice,
            });
        });
    }
}

/// Computes an artificial target delay around `base_ms` with a slight organic jitter.
pub(crate) fn compute_target_ai_delay(base_ms: u64, seed: u64) -> Duration {
    if base_ms == 0 {
        return Duration::ZERO;
    }
    let clamped = base_ms.min(MAX_AI_MOVE_DELAY_MS);
    let jitter_span = (clamped / 4).min(150);
    if jitter_span == 0 {
        return Duration::from_millis(clamped);
    }
    let range = jitter_span * 2 + 1;
    let offset = (seed % range) as i64 - jitter_span as i64;
    let target = (clamped as i64 + offset).max(0) as u64;
    Duration::from_millis(target)
}

/// Computes the shorter pause between a DuckChess piece move and duck placement.
pub(crate) fn compute_duck_step_delay(base_ms: u64) -> Duration {
    if base_ms == 0 {
        return Duration::ZERO;
    }
    let clamped = base_ms.min(MAX_AI_MOVE_DELAY_MS);
    Duration::from_millis((clamped / 2).clamp(200, 450))
}

/// Returns any extra sleep needed after the engine already searched for `elapsed`.
pub(crate) fn remaining_ai_delay(target: Duration, elapsed: Duration) -> Duration {
    target.saturating_sub(elapsed)
}

fn rect_contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

pub fn format_eval_label(cp: i32, outcome: GameOutcome) -> String {
    match outcome {
        GameOutcome::Checkmate(Side::White) => return "M#".to_string(),
        GameOutcome::Checkmate(Side::Black) => return "-M#".to_string(),
        _ => {}
    }
    if cp.abs() >= 25_000 {
        if cp > 0 {
            "+M".to_string()
        } else {
            "-M".to_string()
        }
    } else {
        let pawns = cp as f32 / 100.0;
        if pawns >= 0.05 {
            format!("+{pawns:.1}")
        } else if pawns <= -0.05 {
            format!("{pawns:.1}")
        } else {
            "0.0".to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_delay_zero_disables_delay() {
        assert_eq!(compute_target_ai_delay(0, 123), Duration::ZERO);
        assert_eq!(compute_duck_step_delay(0), Duration::ZERO);
    }

    #[test]
    fn ai_delay_default_stays_in_natural_window() {
        for seed in 0..50u64 {
            let d = compute_target_ai_delay(650, seed);
            assert!(
                d >= Duration::from_millis(500) && d <= Duration::from_millis(800),
                "unexpected delay {d:?} for seed {seed}"
            );
        }
        assert_eq!(compute_duck_step_delay(650), Duration::from_millis(325));
    }

    #[test]
    fn remaining_delay_subtracts_engine_think_time() {
        assert_eq!(
            remaining_ai_delay(Duration::from_millis(650), Duration::from_millis(100)),
            Duration::from_millis(550)
        );
        assert_eq!(
            remaining_ai_delay(Duration::from_millis(650), Duration::from_millis(900)),
            Duration::ZERO
        );
    }

    #[test]
    fn variant_ai_waits_for_due_time_and_undo_cancels_pending_ai() {
        let mut app = App::new(None);
        app.menu.mode = GameMode::Atomic;
        app.menu.opponent = OpponentKind::Ai;
        app.menu.player_side = Side::White;
        app.start_new_game();

        app.execute_command("e2e4");
        assert_eq!(app.game.rules.history().len(), 1);
        assert!(app.game.ai_thinking);
        assert!(app.game.pending_ai.is_some());

        app.perform_undo();
        assert_eq!(app.game.rules.history().len(), 0);
        assert!(!app.game.ai_thinking);
        assert!(app.game.pending_ai.is_none());
    }

    #[test]
    fn variant_ai_executes_when_due_on_tick() {
        let mut app = App::new(None);
        app.menu.mode = GameMode::Atomic;
        app.menu.opponent = OpponentKind::Ai;
        app.menu.player_side = Side::White;
        app.start_new_game();

        app.execute_command("e2e4");
        assert_eq!(app.game.rules.history().len(), 1);

        let pending = app.game.pending_ai.as_mut().expect("pending variant AI");
        pending.due_at = Instant::now() - Duration::from_millis(5);
        app.handle_action(Action::Tick);

        assert_eq!(app.game.rules.history().len(), 2);
        assert!(!app.game.ai_thinking);
        assert!(app.game.pending_ai.is_none());
    }

    #[test]
    fn delay_command_updates_and_clamps_config() {
        let mut app = App::new(None);
        app.execute_command("delay 800");
        assert_eq!(app.config.ai_move_delay_ms, 800);

        app.execute_command("delay 0");
        assert_eq!(app.config.ai_move_delay_ms, 0);

        app.execute_command("delay 99999");
        assert_eq!(app.config.ai_move_delay_ms, MAX_AI_MOVE_DELAY_MS);
    }

    #[test]
    fn update_available_sets_notification_and_updates_playing_status() {
        let mut app = App::new(None);
        app.screen = Screen::Playing;
        app.game.ai_thinking = false;

        app.handle_action(Action::UpdateAvailable("v0.2.0".to_string()));
        assert_eq!(app.available_update.as_deref(), Some("v0.2.0"));
        assert!(app.game.status_msg.contains("v0.2.0"));
        assert!(app.game.status_msg.contains(":update"));
    }

    #[test]
    fn update_finished_clears_available_update_and_sets_notice() {
        let mut app = App::new(None);
        app.available_update = Some("v0.2.0".to_string());
        app.update_in_progress = true;

        app.handle_action(Action::UpdateFinished(Ok(
            "termate v0.2.0 sürümüne güncellendi.".to_string(),
        )));
        assert!(!app.update_in_progress);
        assert!(app.available_update.is_none());
        assert!(app
            .update_notice
            .as_deref()
            .is_some_and(|n| n.contains("v0.2.0") && n.contains(":q")));
    }

    #[test]
    fn key_release_events_are_ignored_on_board_and_menu() {
        let mut app = App::new(None);
        assert_eq!(app.menu.selected_row, 0);

        app.handle_key(KeyEvent::new_with_kind(
            KeyCode::Down,
            KeyModifiers::NONE,
            KeyEventKind::Press,
        ));
        app.handle_key(KeyEvent::new_with_kind(
            KeyCode::Down,
            KeyModifiers::NONE,
            KeyEventKind::Release,
        ));
        assert_eq!(app.menu.selected_row, 1);

        app.menu.opponent = OpponentKind::LocalTwoPlayer;
        app.start_new_game();
        let start_file = app.game.cursor.file;

        app.handle_key(KeyEvent::new_with_kind(
            KeyCode::Right,
            KeyModifiers::NONE,
            KeyEventKind::Press,
        ));
        app.handle_key(KeyEvent::new_with_kind(
            KeyCode::Right,
            KeyModifiers::NONE,
            KeyEventKind::Release,
        ));
        assert_eq!(app.game.cursor.file, start_file + 1);

        app.handle_key(KeyEvent::new_with_kind(
            KeyCode::Right,
            KeyModifiers::NONE,
            KeyEventKind::Repeat,
        ));
        assert_eq!(app.game.cursor.file, start_file + 2);
    }

    #[test]
    fn menu_cycles_between_builtin_stockfish_and_local_2p() {
        let mut app = App::new(None);
        app.menu.selected_row = 1;
        assert_eq!(app.menu.opponent, OpponentKind::Ai);
        assert_eq!(app.menu.engine_kind, AiEngineKind::Builtin);

        app.cycle_menu_option(1);
        assert_eq!(app.menu.opponent, OpponentKind::Ai);
        assert_eq!(app.menu.engine_kind, AiEngineKind::Stockfish);

        app.cycle_menu_option(1);
        assert_eq!(app.menu.opponent, OpponentKind::LocalTwoPlayer);

        app.cycle_menu_option(1);
        assert_eq!(app.menu.opponent, OpponentKind::Ai);
        assert_eq!(app.menu.engine_kind, AiEngineKind::Builtin);

        app.cycle_menu_option(-1);
        assert_eq!(app.menu.opponent, OpponentKind::LocalTwoPlayer);
    }

    #[test]
    fn engine_command_switches_engine_kind() {
        let mut app = App::new(None);
        app.execute_command("engine stockfish");
        assert_eq!(app.menu.engine_kind, AiEngineKind::Stockfish);
        assert_eq!(app.game.engine_kind, AiEngineKind::Stockfish);

        app.execute_command("engine builtin");
        assert_eq!(app.menu.engine_kind, AiEngineKind::Builtin);
        assert_eq!(app.game.engine_kind, AiEngineKind::Builtin);
    }

    #[test]
    fn eval_bar_only_shows_in_standard_modes() {
        let mut app = App::new(None);
        // Default: Classic vs AI -> visible.
        assert!(app.eval_bar_visible());

        for mode in [
            GameMode::EclipseFog,
            GameMode::Blindfold,
            GameMode::Atomic,
            GameMode::DuckChess,
            GameMode::KungFu,
            GameMode::ProtocolRun,
        ] {
            app.menu.mode = mode;
            app.start_new_game();
            assert!(
                !app.eval_bar_visible(),
                "{mode:?} must never expose an evaluation bar"
            );
        }
    }

    #[test]
    fn eval_bar_respects_opponent_config_and_review() {
        let mut app = App::new(None);

        // P2P players default to no engine assistance.
        app.menu.opponent = OpponentKind::P2pPlayer;
        app.start_new_game();
        assert!(!app.eval_bar_visible());

        // Explicit opt-in still works for P2P players.
        app.config.set_eval_bar(EvalBarSetting::Always);
        assert!(app.eval_bar_visible());

        // ...but never leaks in hidden-info modes.
        app.menu.mode = GameMode::EclipseFog;
        app.start_new_game();
        assert!(!app.eval_bar_visible());

        // Review hides the bar instead of showing a stale score.
        app.menu.mode = GameMode::Classic;
        app.menu.opponent = OpponentKind::Ai;
        app.start_new_game();
        app.game.review_ply = Some(0);
        assert!(!app.eval_bar_visible());
    }

    #[test]
    fn eval_toggle_and_command_update_visibility() {
        let mut app = App::new(None);
        assert!(app.eval_bar_visible());
        app.toggle_eval_bar();
        assert!(!app.eval_bar_visible());
        app.execute_command("eval");
        assert!(app.eval_bar_visible());

        app.execute_command("eval off");
        assert!(!app.eval_bar_visible());
        app.execute_command("eval on");
        assert!(app.eval_bar_visible());
        app.execute_command("eval auto");
        assert!(app.eval_bar_visible());

        // Hidden-info mode ignores the toggle and explains why.
        app.menu.mode = GameMode::Blindfold;
        app.start_new_game();
        app.toggle_eval_bar();
        assert!(!app.eval_bar_visible());
        assert!(app.game.status_msg.contains("gizli bilgi"));
    }

    #[test]
    fn hidden_info_modes_redact_status_history_and_exports() {
        let mut app = App::new(None);
        app.menu.mode = GameMode::EclipseFog;
        app.menu.opponent = OpponentKind::LocalTwoPlayer;
        app.start_new_game();
        assert!(app.game.hides_private_info());
        assert!(!app.game.exports_allowed());

        // Eclipse redacts SAN even for the player's own move.
        let played = app
            .game
            .rules
            .apply_move(
                Coord::from_algebraic("e2").unwrap(),
                Coord::from_algebraic("e4").unwrap(),
                None,
            )
            .unwrap();
        app.on_move_applied(&played, Side::White);
        assert!(!app.game.status_msg.contains("e4"));
        assert!(app.game.status_msg.contains("sıra"));
        assert!(app.commentator.last_line.contains("spiker"));

        app.execute_command("export pgn");
        assert!(app.game.status_msg.contains("kapalı"));

        // Blindfold is public for the first four plies, private afterwards.
        app.menu.mode = GameMode::Blindfold;
        app.start_new_game();
        assert!(!app.game.hides_private_info());
        for mv in ["e4", "e5", "Nf3", "Nc6"] {
            app.game.rules.apply_san_or_uci(mv).unwrap();
        }
        assert!(app.game.hides_private_info());
        assert!(!app.game.exports_allowed());

        // Classic never hides information.
        app.menu.mode = GameMode::Classic;
        app.start_new_game();
        assert!(!app.game.hides_private_info());
        assert!(app.game.exports_allowed());
    }
}
