use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Gauge, Paragraph};
use ratatui::Frame;

const FAKE_LOGS: &[&str] = &[
    "   Compiling proc-macro2 v1.0.107",
    "   Compiling libc v0.2.191",
    "   Compiling serde_core v1.0.230",
    "   Compiling tokio v1.54.1",
    "   Compiling hyper-util v0.1.14",
    "   Compiling rustls v0.23.25",
    "   Compiling tonic v0.13.1",
    "   Compiling telemetry-ingest v0.8.4 (/workspace/services/ingest)",
    "   Compiling grpc-router v0.4.2 (/workspace/crates/grpc-router)",
    "   Compiling cache-shard v1.2.0 (/workspace/crates/cache-shard)",
    "   Compiling metrics-exporter v0.9.1 (/workspace/crates/metrics)",
    "    Checking distributed-lock v0.3.7",
    "   Compiling storage-wal v0.6.11 (/workspace/crates/storage-wal)",
    "   Compiling query-planner v2.1.0 (/workspace/crates/query-planner)",
    "    Building [=======================> ] 84/92 crates (release + LTO)",
];

/// Renders a realistic scrolling `cargo build --release` screen for Boss Key (`Ctrl+B`).
pub fn render_boss_screen(frame: &mut Frame, area: Rect, tick_count: u64) {
    frame.render_widget(Clear, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(6),
            Constraint::Length(3),
        ])
        .split(area);

    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " cargo build --release --workspace --locked ",
            Style::default()
                .fg(Color::Rgb(110, 235, 190))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" | elapsed: {}s | jobs: 16", tick_count / 30),
            Style::default().fg(Color::DarkGray),
        ),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(" Terminal — build-runner "),
    );
    frame.render_widget(header, chunks[0]);

    let offset = ((tick_count / 18) as usize) % FAKE_LOGS.len();
    let visible_lines: Vec<Line> = (0..chunks[1].height.saturating_sub(2) as usize)
        .map(|i| {
            let line = FAKE_LOGS[(offset + i) % FAKE_LOGS.len()];
            let color = if line.contains("Checking") {
                Color::Cyan
            } else if line.contains("Building") {
                Color::Yellow
            } else {
                Color::Green
            };
            Line::from(Span::styled(line, Style::default().fg(color)))
        })
        .collect();

    let logs = Paragraph::new(visible_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(" stderr "),
    );
    frame.render_widget(logs, chunks[1]);

    let pct = (((tick_count / 4) % 98) + 1) as u16;
    let gauge = Gauge::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(" LTO ThinLink (Ctrl+B to resume) "),
        )
        .gauge_style(Style::default().fg(Color::Green).bg(Color::Rgb(24, 28, 34)))
        .percent(pct);
    frame.render_widget(gauge, chunks[2]);
}
