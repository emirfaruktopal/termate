# ♟️ termate

**Living Terminal Chess in Rust** — 60 FPS terminal shader effects (`tachyonfx`), crisp half-block Staunton pixel pieces, 8 distinct game modes, compile-wait tactical puzzles (`termate wrap`), zero-asset procedural sound synthesis, and serverless encrypted P2P multiplayer (`iroh`) in a single binary.

---

## ⚡ Quick Install (No Rust or Compilation Required)

### Linux & macOS
```sh
curl -fsSL https://raw.githubusercontent.com/emirfaruktopal/termate/main/install.sh | sh
```
*(Installs to `~/.local/bin/termate` by default with SHA-256 verification. Override with `TERMATE_INSTALL_DIR=/usr/local/bin`.)*

### Windows (PowerShell)
```powershell
irm https://raw.githubusercontent.com/emirfaruktopal/termate/main/install.ps1 | iex
```

### Prebuilt Binaries
Download the archive for your platform (`Linux x86_64/ARM64`, `macOS Apple Silicon/Intel`, `Windows x86_64`) directly from the [GitHub Releases](https://github.com/emirfaruktopal/termate/releases) page.

### Build from Source (Optional)
```sh
cargo install --git https://github.com/emirfaruktopal/termate termate-tui
```
*(On Debian/Ubuntu Linux, building from source requires `sudo apt-get install libasound2-dev pkg-config`.)*

---

## 🎮 What Makes `termate` Different?

* **Living Shader TUI:** Powered by `ratatui` + `tachyonfx` with capture bursts, pulsing check glows, 3×3 atomic explosion shockwaves, 24-bit color themes, and 4 piece rendering styles (`Half-Block Pixel`, `Pixel + Letter`, `Unicode`, `Minimal ASCII`).
* **8 Playable Modes:**
  * **Classic & Chess960:** Full FIDE rules, Scharnagl 0–959 setups, ECO opening detection, live evaluation bar, and Time-Travel Replay (`[` / `]` to scrub history, `Enter` to branch an alternate timeline).
  * **Eclipse (Fog of War + Radar Ping):** Only squares your pieces see are visible; hidden adjacent enemy units pulse as `~?~` radar interference. Win by capturing the enemy King.
  * **Atomic:** Every capture triggers a 3×3 explosion (pawns survive adjacent blasts; kings cannot capture).
  * **Duck Chess:** Move a piece, then place the neutral rubber Duck (`🦆`) onto any empty square to block sliding rays and jumps.
  * **Kung-Fu (Real-Time):** No turns—move any piece as soon as its individual cooldown bar finishes recharging.
  * **Protocol Run (Roguelike):** Survive 5 escalating waves by drafting rule-breaking cards (`OVERCLOCK`, `PHANTOM PAWN`, `EMP LOCK`, `AEGIS SHIELD`, `SNIPER BISHOP`, and more).
  * **Blindfold:** Pieces vanish after ply 4; use limited **`v` (Peek)** charges to memorize the board.
* **`termate wrap <command...>` (Compile-Wait Mode):** Run a long build, test suite, or download in the background while solving tactical puzzles under a live streaming status banner.
* **Built-In Personality AI:** No external Stockfish installation needed—play offline against `Aggressive`, `Solid`, or `Chaotic` AI profiles across 4 difficulty levels.
* **Training & Insights:**
  * **Guess the GM Move (`G` / `termate guess`):** Step through classic master games or load your own `.pgn` file and match moves against Grandmasters.
  * **Grandmaster Twin DNA (`D`):** Tracks your tactical habits (`~/.local/share/termate/stats.json`) and calculates your style affinity against Tal, Capablanca, Fischer, Petrosian, and Carlsen.
  * **Threat Assist (`a`), Tactical Heatmap (`H`), Live Commentator (`c`), & Right-Click Marks.**
* **Serverless Encrypted P2P (`iroh`):** Host and join games with zero accounts or API tokens (`termate host`, `termate join <ticket>`), plus live spectators (`termate watch <ticket>`) and in-game chat (`:say <msg>`).
* **One-Command Exports (`:export`):** Save matches as self-contained **animated SVGs** (`:export svg`), **asciinema v2 recordings** (`:export cast`), or **PGN** (`:export pgn`).
* **Procedural Audio & Boss Key (`Ctrl+B`):** Zero-asset synthesized sound effects (`s` to mute, auto-disabled over SSH) and an instant fake `cargo build --release` Boss Key screen.

---

## 🚀 CLI Commands

```sh
termate                         # Launch interactive TUI menu
termate puzzle                  # Start Tactical Puzzle Rush
termate wrap cargo build        # Solve puzzles while a shell command runs
termate guess [file.pgn]        # Play Guess the GM Move (built-in or custom PGN)
termate host --mode eclipse     # Host encrypted P2P room (classic, chess960, eclipse, atomic, duck)
termate join <termate1_ticket>  # Join a P2P room as opponent
termate watch <termate1_ticket> # Watch a P2P match as a live spectator
```

---

## ⌨️ Controls & Shortcuts

| Input | Action |
| :--- | :--- |
| `h/j/k/l`, Arrows, or Left Click | Move cursor / select & move pieces |
| Right Click | Toggle tactical planning highlight on a square |
| `:` | Command & SAN bar (`:Nf3`, `:export svg`, `:say hi`, `:dna`, `:resign`) |
| `p` / `t` | Cycle piece rendering style / color theme |
| `H` | Toggle square-control Threat Heatmap |
| `a` / `c` / `s` | Toggle Threat Assist / Live Commentator / Sound |
| `[` / `]` / `u` | Time-Travel history scrub / Undo move |
| `D` / `v` / `f` | Grandmaster DNA modal / Blindfold Peek / Flip board |
| `Ctrl+B` | Boss Key (instant fake build screen) |

---

## ⚙️ Configuration

Preferences are automatically saved to `~/.config/termate/config.toml`:

```toml
theme_idx = 0
piece_style = "halfblock" # halfblock | labeled | unicode | minimal
muted = false
commentator_enabled = true
assist_enabled = true
# Optional custom board colors:
# light_sq_hex = "#c4a47c"
# dark_sq_hex = "#765034"
```

---

## 📄 License

Licensed under the [MIT License](LICENSE).
