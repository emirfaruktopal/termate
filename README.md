![termate banner](assets/termate-banner-2171x724.png)

# termate

A terminal chess client and variant arena written in Rust.

`termate` runs as a single binary with a built-in AI engine, shader-driven terminal UI (`ratatui` + `tachyonfx`), eight game modes, compile-wait tactical puzzles, procedural sound synthesis, and encrypted peer-to-peer multiplayer over QUIC (`iroh`).

## Installation

Prebuilt binaries are published on the [Releases](https://github.com/emirfaruktopal/termate/releases) page for Linux (`x86_64`, `aarch64`), macOS (`arm64`, `x86_64`), and Windows (`x86_64`). No Rust toolchain or external chess engine is required.

### Linux and macOS

```sh
curl -fsSL https://raw.githubusercontent.com/emirfaruktopal/termate/main/install.sh | sh
```

Installs to `~/.local/bin/termate` by default and verifies the archive against `SHA256SUMS.txt`. Set `TERMATE_INSTALL_DIR` to change the destination directory.

### Windows (PowerShell)

```powershell
irm https://raw.githubusercontent.com/emirfaruktopal/termate/main/install.ps1 | iex
```

### From source

```sh
cargo install --git https://github.com/emirfaruktopal/termate termate-tui
```

On Debian/Ubuntu, building from source requires `libasound2-dev` and `pkg-config`.

### Updating

`termate` checks for new releases in the background at startup and notifies you in the menu or in-game bar when an update is available. Update directly from the app (`U` in the menu or `:update` in-game) or from the shell:

```sh
termate update         # Download and install the latest release
termate update --check # Check if a newer release exists
```

### Uninstalling

```sh
termate uninstall          # Remove the binary (prompts for confirmation)
termate uninstall --purge  # Also remove ~/.config/termate and local stats
```

Or via standalone uninstall scripts:

```sh
curl -fsSL https://raw.githubusercontent.com/emirfaruktopal/termate/main/uninstall.sh | sh
```

Pass `--purge` (or `TERMATE_PURGE=1`) to also remove saved config and stats. On Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/emirfaruktopal/termate/main/uninstall.ps1 | iex
```

## Game Modes

- **Classic & Chess960:** Full FIDE rules, Scharnagl 0–959 setups, ECO opening recognition, a toggleable live evaluation bar (`e` / `:eval`, only shown in this mode family), and history scrubbing (`[` / `]`, `Enter` to branch from any ply).
- **Eclipse:** Fog of war where only squares seen by your pieces are revealed; hidden adjacent enemy units show up as radar interference (`~?~`). Win by capturing the enemy king.
- **Atomic:** Captures trigger a 3×3 blast that removes non-pawn pieces on adjacent squares. Kings cannot capture.
- **Duck Chess:** Move a piece, then place the neutral blocker duck on any empty square to obstruct rays and jumps.
- **Kung-Fu:** Real-time chess without turns. Each piece has an independent cooldown timer before it can move again.
- **Protocol Run:** Five-wave roguelike run where clearing a wave lets you draft rule modifiers (`OVERCLOCK`, `PHANTOM PAWN`, `EMP LOCK`, `AEGIS SHIELD`, `SNIPER BISHOP`, and reinforcements).
- **Blindfold:** Hides all pieces after ply 4 with three temporary `v` (peek) charges.

## Features

- **Compile-wait puzzles (`termate wrap`):** Run a long shell command or build in the background while solving tactical puzzles under a live output banner.
- **Built-in AI & Stockfish (UCI):** Built-in alpha-beta + quiescence search with `Aggressive`, `Solid`, and `Chaotic` profiles across four difficulty levels, plus optional **Stockfish (UCI)** engine support (auto-detected on `PATH`, mapped to Skill Level / Elo ratings, with `UCI_Chess960` support and automatic fallback).
- **Half-block Staunton sprites:** Custom 24-bit pixel-art pieces with automatic fallback to Unicode or ASCII on compact terminals.
- **Training tools:** Guess the GM Move (`G` or `termate guess`), playstyle DNA matching (`D`), threat assist (`a`), square-control heatmap (`H`), live commentator (`c`), and right-click planning marks.
- **Serverless P2P multiplayer:** Host (`termate host`), join (`termate join <ticket>`), or spectate (`termate watch <ticket>`) matches over encrypted `iroh` QUIC streams with in-game `:say` chat.
- **Exports:** Save any game as an animated SVG (`:export svg`), an asciinema v2 `.cast` recording (`:export cast`), or standard PGN (`:export pgn`).
- **Procedural audio & boss key:** Synthesized move/capture/explosion audio (`s` to mute, automatically disabled over SSH) and a `Ctrl+B` screen switch to a simulated `cargo build` view.

## CLI Usage

```sh
termate                         # Launch interactive TUI menu
termate --engine stockfish      # Launch using external Stockfish UCI engine
termate --stockfish /path/to/sf # Use a custom Stockfish binary path
termate puzzle                  # Start tactical puzzle rush
termate wrap cargo build        # Solve puzzles while a command runs
termate guess [file.pgn]        # Guess the GM move (built-in or custom PGN)
termate host --mode eclipse     # Host P2P room (classic, chess960, eclipse, atomic, duck)
termate join <termate1_ticket>  # Join a P2P room as player
termate watch <termate1_ticket> # Join a P2P room as spectator
termate install [--dir <path>]  # Install binary into PATH directory (~/.local/bin)
termate update [--check]        # Check or self-update to the latest release
termate uninstall [--purge]     # Remove binary (and optional config/stats with --purge)
```

## Keybindings

| Key / Action | Description |
| :--- | :--- |
| `h/j/k/l`, Arrows, Left Click | Move cursor / select and move pieces |
| Right Click | Toggle planning highlight on a square |
| `:` | Open command/SAN bar (`:Nf3`, `:engine stockfish`, `:stockfish <path>`, `:eval on\|off\|auto`, `:delay 650`, `:export svg`, `:update`, `:resign`) |
| `p` / `t` | Cycle piece style / color theme |
| `H` | Toggle square-control heatmap |
| `e` | Toggle evaluation bar (Classic/Chess960 only; never in hidden-info modes) |
| `a` / `c` / `s` | Toggle threat assist / commentator / audio |
| `[` / `]` / `u` | Scrub move history / undo |
| `D` / `v` / `f` | Playstyle DNA / blindfold peek / flip board |
| `Ctrl+B` | Toggle boss key screen |

## Configuration

Settings are persisted to `~/.config/termate/config.toml`:

```toml
theme_idx = 0
piece_style = "halfblock" # halfblock | labeled | unicode | minimal
muted = false
commentator_enabled = true
assist_enabled = true
ai_move_delay_ms = 650
ai_engine = "builtin" # builtin | stockfish
eval_bar = "auto" # auto | on | off  (supported modes only: classic, chess960)
# stockfish_path = "/usr/bin/stockfish"
# light_sq_hex = "#c4a47c"
# dark_sq_hex = "#765034"
```

To use the optional Stockfish engine, install `stockfish` on your `PATH` (`sudo apt install stockfish`, `sudo pacman -S stockfish`, `brew install stockfish`, or `winget install Stockfish.Stockfish`) or point `:stockfish /path/to/stockfish` directly to the binary.

The evaluation bar is intentionally unavailable in Eclipse, Blindfold, Atomic, Duck, Kung-Fu, and Protocol Run: those modes either hide information or use non-standard scoring, so a centipawn bar would leak hidden pieces or display misleading values. In P2P player games it defaults off for fair play; `eval_bar = "on"` opts in.

While information is hidden (Eclipse from the first move, Blindfold after ply 4), the sidebar also redacts the SAN move list and captured-material panel, threat assist stops giving verdicts, move/capture flashes are suppressed on unseen squares, and `:export` is blocked until the game ends. The live commentator stays silent instead of feeding eval-based hints.

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) for development setup, build/test commands, and pull request guidelines, and follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## License

* Source code: [MIT License](LICENSE)
* Documentation and visual assets (`README.md`, `assets/`): [Creative Commons Attribution 4.0 International (CC-BY-4.0)](LICENSE-CC-BY-4.0)
