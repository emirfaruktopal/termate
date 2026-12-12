pub mod custom_ai;
pub mod eval;
pub mod personality;
pub mod search;
pub mod uci;

pub use custom_ai::find_move_for_rules;
pub use eval::evaluate_fen;
pub use personality::{AiDifficulty, AiEngineKind, AiPersonality};
pub use search::{AiEngine, EngineConfig, SearchResult};
pub use uci::{detect_stockfish_path, stockfish_install_hint, StockfishEngine};
