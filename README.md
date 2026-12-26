# checkers-tui

Checkers in your terminal, built with [Ratatui](https://ratatui.rs) and
[checke-rs](https://github.com/jusexton/checke-rs).

![A new game on Easy, with the board on the left and the game panel on the right](art/board.png)

## Features

- Singleplayer against the computer on Easy, Medium or Hard
- Highlighting for the selected piece, its destinations and the last turn
- A turn history in standard checkers notation
- A board that scales with the size of your terminal

Multiplayer is planned but not available yet.

## Running

You need Rust 1.88 or later and a terminal of at least 56×18.

```sh
cargo run --release
```

To install the `checkers-tui` command instead:

```sh
cargo install --path .
```

## Controls

| Key                      | In the menus                     | In a game                                             |
| ------------------------ | -------------------------------- | ----------------------------------------------------- |
| Arrows, `hjkl` or `wasd` | Up and down choose an option     | Move the cursor                                       |
| `Enter` or `Space`       | Confirm                          | Select a piece or a destination                       |
| `Esc`                    | Go back from the difficulty menu | Deselect                                              |
| `q`                      | Quit                             | Leave the game (`y` to confirm, `n` or `Esc` to stay) |
| `Ctrl+C`                 | Quit                             | Quit without confirming                               |

Games are not saved.

## How to play

You play black, starting at the bottom, and move first. The rules are those of American checkers:

- Pieces move diagonally forward. A piece that reaches the far row is crowned and can then move
  backward too.
- Captures are mandatory. If more than one is available, you choose which to take.
- A multi-jump is entered one jump at a time. `Esc` starts it over.
- A player with no legal move loses.
- The game is drawn after 40 moves by each player without a capture or an uncrowned piece moving,
  or when a position occurs three times.

## Difficulty

The computer is stronger the further it looks ahead, counting the turns of both players. It also
follows exchanges of captures to their end.

| Difficulty | Turns ahead |
| ---------- | ----------- |
| Easy       | 1           |
| Medium     | 5           |
| Hard       | 10          |

The computer is deterministic: playing the same turns again gets the same replies.

## Development

```sh
cargo test
cargo clippy --all-targets
```

| File          | Contents                             |
| ------------- | ------------------------------------ |
| `src/app.rs`  | Screens and keyboard input           |
| `src/game.rs` | Turn entry and the computer opponent |
| `src/ui.rs`   | Drawing                              |
