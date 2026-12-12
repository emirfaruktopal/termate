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

- **Classic & Chess960:** Full FIDE rules, Scharnagl 0–959 setups, ECO opening recognition, live evaluation bar, and history scrubbing (`[` / `]`, `Enter` to branch from any ply).
- **Eclipse:** Fog of war where only squares seen by your pieces are revealed; hidden adjacent enemy units show up as radar interference (`~?~`). Win by capturing the enemy king.
- **Atomic:** Captures trigger a 3×3 blast that removes non-pawn pieces on adjacent squares. Kings cannot capture.
- **Duck Chess:** Move a piece, then place the neutral blocker duck on any empty square to obstruct rays and jumps.
- **Kung-Fu:** Real-time chess without turns. Each piece has an independent cooldown timer before it can move again.
- **Protocol Run:** Five-wave roguelike run where clearing a wave lets you draft rule modifiers (`OVERCLOCK`, `PHANTOM PAWN`, `EMP LOCK`, `AEGIS SHIELD`, `SNIPER BISHOP`, and reinforcements).
- **Blindfold:** Hides all pieces after ply 4 with three temporary `v` (peek) charges.

## Features

- **Compile-wait puzzles (`termate wrap`):** Run a long shell command or build in the background while solving tactical puzzles under a live output banner.
- **Built-in AI:** Alpha-beta + quiescence search with `Aggressive`, `Solid`, and `Chaotic` profiles across four difficulty levels.
- **Half-block Staunton sprites:** Custom 24-bit pixel-art pieces with automatic fallback to Unicode or ASCII on compact terminals.
- **Training tools:** Guess the GM Move (`G` or `termate guess`), playstyle DNA matching (`D`), threat assist (`a`), square-control heatmap (`H`), live commentator (`c`), and right-click planning marks.
- **Serverless P2P multiplayer:** Host (`termate host`), join (`termate join <ticket>`), or spectate (`termate watch <ticket>`) matches over encrypted `iroh` QUIC streams with in-game `:say` chat.
- **Exports:** Save any game as an animated SVG (`:export svg`), an asciinema v2 `.cast` recording (`:export cast`), or standard PGN (`:export pgn`).
- **Procedural audio & boss key:** Synthesized move/capture/explosion audio (`s` to mute, automatically disabled over SSH) and a `Ctrl+B` screen switch to a simulated `cargo build` view.

## CLI Usage

```sh
termate                         # Launch interactive TUI menu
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
| `:` | Open command/SAN bar (`:Nf3`, `:export svg`, `:delay 650`, `:update`, `:say hi`, `:dna`, `:resign`) |
| `p` / `t` | Cycle piece style / color theme |
| `H` | Toggle square-control heatmap |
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
# light_sq_hex = "#c4a47c"
# dark_sq_hex = "#765034"
```

## License

[MIT](LICENSE)
