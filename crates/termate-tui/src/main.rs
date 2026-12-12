mod app;
mod boss;
mod cli;
mod config;
mod effects;
mod manage;
mod pieces;
mod theme;
mod ui;

use app::{Action, App};
use termate_core::Side;
use termate_net::{connect_peer, start_host, P2pEvent};
use clap::Parser;
use cli::{parse_p2p_mode, Cli, Commands};
use crossterm::event::{DisableMouseCapture, EnableMouseCapture, Event, EventStream};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use futures::StreamExt;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io::{self, Stdout};
use std::panic;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

struct TerminalGuard;

impl TerminalGuard {
    fn init() -> io::Result<Terminal<CrosstermBackend<Stdout>>> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        Terminal::new(backend)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen, DisableMouseCapture);
    }
}

fn spawn_wrapped_command(cmd: Vec<String>, tx: mpsc::UnboundedSender<Action>) {
    tokio::spawn(async move {
        let Some((prog, args)) = cmd.split_first() else {
            let _ = tx.send(Action::WrapFinished(1));
            return;
        };
        let mut child = match Command::new(prog)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(Action::WrapLine(format!("Başlatılamadı: {e}")));
                let _ = tx.send(Action::WrapFinished(127));
                return;
            }
        };

        if let Some(stdout) = child.stdout.take() {
            let tx_out = tx.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = tx_out.send(Action::WrapLine(line));
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let tx_err = tx.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = tx_err.send(Action::WrapLine(line));
                }
            });
        }

        let code = match child.wait().await {
            Ok(status) => status.code().unwrap_or(1),
            Err(_) => 1,
        };
        let _ = tx.send(Action::WrapFinished(code));
    });
}

fn forward_p2p_events(
    mut evt_rx: mpsc::UnboundedReceiver<P2pEvent>,
    tx: mpsc::UnboundedSender<Action>,
) {
    tokio::spawn(async move {
        while let Some(evt) = evt_rx.recv().await {
            if tx.send(Action::Net(evt)).is_err() {
                break;
            }
        }
    });
}

fn spawn_update_checker(tx: mpsc::UnboundedSender<Action>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30 * 60));
        loop {
            interval.tick().await;
            if let Ok(Some(tag)) = tokio::task::spawn_blocking(manage::check_for_update).await {
                if tx.send(Action::UpdateAvailable(tag)).is_err() {
                    break;
                }
            }
        }
    });
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let cli = Cli::parse();

    // Establish P2P connection before entering raw terminal mode so errors/tickets print clearly.
    enum StartupP2p {
        Host {
            mode: termate_core::GameMode,
            handle: termate_net::P2pHandle,
        },
        Client {
            info: termate_net::ClientJoinInfo,
        },
    }

    let mut startup_p2p: Option<StartupP2p> = None;
    let mut deferred_cmd: Option<Commands> = None;

    match cli.command {
        Some(Commands::Host { mode }) => {
            let game_mode = parse_p2p_mode(&mode);
            eprintln!("P2P oda başlatılıyor ({})...", game_mode.label());
            match start_host(game_mode, Side::White).await {
                Ok(handle) => {
                    let ticket_path = std::env::temp_dir().join("termate_ticket.txt");
                    let _ = std::fs::write(&ticket_path, &handle.ticket);
                    eprintln!("Oda Bileti ({}):\n{}\n", ticket_path.display(), handle.ticket);
                    startup_p2p = Some(StartupP2p::Host {
                        mode: game_mode,
                        handle,
                    });
                }
                Err(e) => {
                    eprintln!("P2P Host başlatılamadı: {e}");
                    return Ok(());
                }
            }
        }
        Some(Commands::Join { ticket }) => {
            eprintln!("P2P odaya bağlanılıyor...");
            match connect_peer(&ticket, false).await {
                Ok(info) => {
                    startup_p2p = Some(StartupP2p::Client { info });
                }
                Err(e) => {
                    eprintln!("Bağlantı hatası: {e}");
                    return Ok(());
                }
            }
        }
        Some(Commands::Watch { ticket }) => {
            eprintln!("P2P izleyici olarak bağlanılıyor...");
            match connect_peer(&ticket, true).await {
                Ok(info) => {
                    startup_p2p = Some(StartupP2p::Client { info });
                }
                Err(e) => {
                    eprintln!("İzleme bağlantısı hatası: {e}");
                    return Ok(());
                }
            }
        }
        Some(Commands::Install { dir }) => {
            match manage::perform_install(dir) {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("Kurulum hatası: {e}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        Some(Commands::Update { check, force }) => {
            if check {
                let repo = manage::configured_repo();
                match manage::fetch_latest_tag(&repo) {
                    Ok(raw) => {
                        let latest = manage::normalize_tag(&raw);
                        if manage::is_newer_version(manage::CURRENT_VERSION, &latest) {
                            println!(
                                "Yeni sürüm mevcut: {latest} (mevcut: v{}). Güncellemek için: termate update",
                                manage::CURRENT_VERSION
                            );
                        } else {
                            println!(
                                "termate v{} güncel (son sürüm: {latest}).",
                                manage::CURRENT_VERSION
                            );
                        }
                    }
                    Err(e) => {
                        eprintln!("Güncelleme kontrolü başarısız: {e}");
                        std::process::exit(1);
                    }
                }
            } else {
                match manage::perform_self_update(force) {
                    Ok(msg) => println!("{msg}"),
                    Err(e) => {
                        eprintln!("Güncelleme hatası: {e}");
                        std::process::exit(1);
                    }
                }
            }
            return Ok(());
        }
        Some(Commands::Uninstall { yes, purge }) => {
            match manage::perform_uninstall(yes, purge) {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("Kaldırma hatası: {e}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        other => deferred_cmd = other,
    }

    let prev_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen, DisableMouseCapture);
        prev_hook(info);
    }));

    let mut terminal = TerminalGuard::init()?;
    let _guard = TerminalGuard;

    let (tx, mut rx) = mpsc::unbounded_channel::<Action>();
    let mut app = App::new(Some(tx.clone()));
    app.apply_cli_engine_overrides(cli.engine.as_deref(), cli.stockfish);
    spawn_update_checker(tx.clone());

    if let Some(p2p) = startup_p2p {
        match p2p {
            StartupP2p::Host { mode, handle } => {
                app.start_p2p_session(
                    mode,
                    Some(Side::White),
                    handle.ticket,
                    handle.cmd_tx,
                    Vec::new(),
                    true,
                );
                forward_p2p_events(handle.evt_rx, tx.clone());
            }
            StartupP2p::Client { info } => {
                app.start_p2p_session(
                    info.mode,
                    info.assigned_side,
                    info.handle.ticket,
                    info.handle.cmd_tx,
                    info.history_uci,
                    false,
                );
                forward_p2p_events(info.handle.evt_rx, tx.clone());
            }
        }
    } else {
        match deferred_cmd {
            None => {}
            Some(Commands::Puzzle) => app.open_puzzle_rush(None),
            Some(Commands::Wrap { cmd }) => {
                let label = cmd.join(" ");
                app.open_puzzle_rush(Some(label));
                spawn_wrapped_command(cmd, tx.clone());
            }
            Some(Commands::Guess { pgn }) => {
                if let Some(path) = pgn {
                    if let Ok(text) = std::fs::read_to_string(&path) {
                        let name = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("PGN");
                        app.open_guess_gm(Some((name, &text)));
                    } else {
                        app.open_guess_gm(None);
                    }
                } else {
                    app.open_guess_gm(None);
                }
            }
            Some(
                Commands::Host { .. }
                | Commands::Join { .. }
                | Commands::Watch { .. }
                | Commands::Install { .. }
                | Commands::Update { .. }
                | Commands::Uninstall { .. },
            ) => {}
        }
    }

    let mut events = EventStream::new();
    let mut tick_interval = tokio::time::interval(Duration::from_millis(33));

    terminal.draw(|f| ui::render(f, &mut app))?;

    loop {
        tokio::select! {
            _ = tick_interval.tick() => {
                app.handle_action(Action::Tick);
                terminal.draw(|f| ui::render(f, &mut app))?;
            }
            maybe_ev = events.next() => {
                match maybe_ev {
                    Some(Ok(Event::Key(key))) => {
                        if key.kind == crossterm::event::KeyEventKind::Release {
                            continue;
                        }
                        app.handle_action(Action::Key(key));
                    }
                    Some(Ok(Event::Mouse(mouse))) => {
                        app.handle_action(Action::Mouse(mouse));
                    }
                    Some(Ok(Event::Resize(_, _))) => {}
                    Some(Err(_)) | None => {
                        app.handle_action(Action::Quit);
                    }
                    _ => {}
                }
                if app.should_quit {
                    break;
                }
                terminal.draw(|f| ui::render(f, &mut app))?;
            }
            Some(action) = rx.recv() => {
                app.handle_action(action);
                if app.should_quit {
                    break;
                }
                terminal.draw(|f| ui::render(f, &mut app))?;
            }
        }
    }

    if let Some(p2p_tx) = &app.game.p2p_tx {
        let _ = p2p_tx.send(termate_net::P2pCommand::Shutdown);
    }

    drop(_guard);
    if let Some(w) = app.wrap {
        if let Some(code) = w.finished_code {
            println!("termate wrap '{}' tamamlandı (exit {code})", w.cmd_label);
        } else {
            println!("termate wrap '{}' arka planda çalışırken çıkıldı.", w.cmd_label);
        }
    }

    Ok(())
}
