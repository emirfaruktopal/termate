use termate_core::GameMode;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "termate",
    version,
    about = "Living Terminal Chess — Shader TUI, Variant Arena, Puzzle Wrap & P2P"
)]
pub struct Cli {
    /// Satranç motoru seçimi: builtin (dahili Rust AI) veya stockfish (UCI)
    #[arg(long, value_name = "ENGINE")]
    pub engine: Option<String>,
    /// Özel Stockfish ikili dosya yolu
    #[arg(long, value_name = "PATH")]
    pub stockfish: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Taktik Bulmaca (Puzzle Rush) modunu başlat
    Puzzle,
    /// Bir komut arkada çalışırken (ör. cargo build) taktik bulmaca çöz
    Wrap {
        /// Çalıştırılacak komut ve argümanları (ör. termate wrap cargo build --release)
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        cmd: Vec<String>,
    },
    /// Büyükusta hamlesini tahmin et (opsiyonel özel .pgn dosyası ile)
    Guess {
        /// Özel PGN dosya yolu
        pgn: Option<PathBuf>,
    },
    /// Sunucusuz şifreli P2P satranç odası kur (arkadaşın için bilet üretir)
    Host {
        /// Oyun modu: classic, chess960, eclipse, atomic, duck
        #[arg(long, default_value = "classic")]
        mode: String,
    },
    /// Bir P2P satranç odasına rakip olarak katıl
    Join {
        /// Host tarafından verilen termate1_... oda bileti
        ticket: String,
    },
    /// Bir P2P satranç maçını canlı izle (spectator)
    Watch {
        /// Host tarafından verilen termate1_... oda bileti
        ticket: String,
    },
    /// termate ikili dosyasını PATH kurulum dizinine kur/kopyala
    Install {
        /// Özel hedef kurulum dizini (varsayılan: ~/.local/bin)
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Yeni sürümü kontrol et ve GitHub Releases üzerinden güncelle
    #[command(visible_alias = "upgrade")]
    Update {
        /// Sadece yeni sürüm olup olmadığını kontrol et, indirme yapma
        #[arg(long)]
        check: bool,
        /// Aynı sürümde olsa bile yeniden indirip kur
        #[arg(long)]
        force: bool,
    },
    /// Kurulu termate uygulamasını sistemden kaldır
    Uninstall {
        /// Onay sormadan doğrudan kaldır
        #[arg(short = 'y', long)]
        yes: bool,
        /// Ayar (~/.config/termate) ve istatistik dosyalarını da sil
        #[arg(long)]
        purge: bool,
    },
}

pub fn parse_p2p_mode(s: &str) -> GameMode {
    match s.trim().to_ascii_lowercase().as_str() {
        "chess960" | "960" => GameMode::Chess960,
        "eclipse" | "fog" => GameMode::EclipseFog,
        "atomic" => GameMode::Atomic,
        "duck" => GameMode::DuckChess,
        _ => GameMode::Classic,
    }
}
