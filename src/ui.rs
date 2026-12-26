use checke_rs::board::{BoardStatus, DrawReason, Piece};
use checke_rs::position::Square;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Text};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph, Wrap};

use crate::app::{App, MainMenuItem, Screen};
use crate::game::{Difficulty, Game, HUMAN, square_at};

// Indexed colors, since not every terminal supports RGB.
const LIGHT_SQUARE: Color = Color::Indexed(223);
const DARK_SQUARE: Color = Color::Indexed(137);
const LAST_MOVE: Color = Color::Indexed(110);
const DESTINATION: Color = Color::Indexed(150);
const SELECTED: Color = Color::Indexed(71);
const CURSOR: Color = Color::Indexed(220);
const BLACK_PIECE: Color = Color::Indexed(16);
const RED_PIECE: Color = Color::Indexed(124);
const CROWN: Color = Color::Indexed(226);
const SQUARE_NUMBER: Color = Color::Indexed(236);

// Width and height of one square, largest first.
const CELL_SIZES: [(u16, u16); 3] = [(7, 3), (5, 2), (3, 1)];
const PANEL_WIDTH: u16 = 30;

pub fn draw(frame: &mut Frame, app: &App) {
    match &app.screen {
        Screen::MainMenu { selected } => draw_main_menu(frame, *selected),
        Screen::DifficultyMenu { selected } => draw_difficulty_menu(frame, *selected),
        Screen::Game {
            game,
            confirming_leave,
        } => {
            draw_game(frame, game);
            if *confirming_leave {
                draw_leave_confirmation(frame);
            }
        }
    }
}

fn draw_main_menu(frame: &mut Frame, selected: usize) {
    let items = MainMenuItem::ALL.map(|item| match item {
        MainMenuItem::Singleplayer => ListItem::new("Singleplayer"),
        MainMenuItem::Multiplayer => ListItem::new("Multiplayer (coming soon)").dim(),
        MainMenuItem::Quit => ListItem::new("Quit"),
    });
    draw_menu(
        frame,
        " Checkers-tui ",
        items.into(),
        selected,
        "↑/↓ choose · Enter select · q quit",
    );
}

fn draw_difficulty_menu(frame: &mut Frame, selected: usize) {
    let items = Difficulty::ALL.map(|difficulty| ListItem::new(difficulty.label()));
    draw_menu(
        frame,
        " Difficulty ",
        items.into(),
        selected,
        "↑/↓ choose · Enter start · Esc back",
    );
}

fn draw_menu(frame: &mut Frame, title: &str, items: Vec<ListItem>, selected: usize, help: &str) {
    let area = frame
        .area()
        .centered(Constraint::Length(40), Constraint::Length(8));
    let [list_area, help_area] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);

    let list = List::new(items)
        .block(Block::bordered().title(Line::from(title).bold().centered()))
        .highlight_symbol("▶ ")
        .highlight_style(Style::new().bold().reversed());
    let mut state = ListState::default().with_selected(Some(selected));

    frame.render_stateful_widget(list, list_area, &mut state);
    frame.render_widget(Line::from(help).dim().centered(), help_area);
}

fn draw_leave_confirmation(frame: &mut Frame) {
    let area = frame
        .area()
        .centered(Constraint::Length(34), Constraint::Length(5));
    let text = Text::from(vec![
        Line::from("This game will not be saved."),
        Line::default(),
        Line::from("y leave · n stay").bold(),
    ])
    .centered();
    let block = Block::bordered().title(Line::from(" Leave game? ").bold().centered());

    frame.render_widget(Clear, area);
    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn draw_game(frame: &mut Frame, game: &Game) {
    let area = frame.area();
    let cell_size = CELL_SIZES.into_iter().find(|(width, height)| {
        width * 8 + 2 + PANEL_WIDTH <= area.width && height * 8 + 2 <= area.height
    });
    let Some((width, height)) = cell_size else {
        let message = "Enlarge the terminal to see the board.\nq leaves the game.";
        frame.render_widget(Paragraph::new(message).wrap(Wrap { trim: true }), area);
        return;
    };

    let board_width = width * 8 + 2;
    let board_height = height * 8 + 2;
    let area = area.centered(
        Constraint::Length(board_width + PANEL_WIDTH),
        // The panel needs more rows than the smallest board.
        Constraint::Length(board_height.max(18)),
    );
    let [board_area, panel_area] = Layout::horizontal([
        Constraint::Length(board_width),
        Constraint::Length(PANEL_WIDTH),
    ])
    .areas(area);

    let board_area = Rect {
        height: board_height,
        ..board_area
    };
    let block = Block::bordered();
    let squares_area = block.inner(board_area);
    frame.render_widget(block, board_area);
    draw_board(frame.buffer_mut(), squares_area, (width, height), game);
    draw_panel(frame, panel_area, game);
}

fn draw_board(buffer: &mut Buffer, area: Rect, (width, height): (u16, u16), game: &Game) {
    let destinations = game.destinations();
    let last_move: Vec<Square> = game
        .history()
        .last()
        .into_iter()
        .flat_map(|turn| turn.moves())
        .flat_map(|m| [m.source(), m.destination()])
        .collect();

    for row in 0..8 {
        for column in 0..8 {
            let square = square_at((row, column));
            let is_one_of = |squares: &[Square]| square.is_some_and(|s| squares.contains(&s));

            let background = if game.cursor() == (row, column) {
                CURSOR
            } else if square.is_some() && square == game.selected() {
                SELECTED
            } else if is_one_of(&destinations) {
                DESTINATION
            } else if is_one_of(&last_move) {
                LAST_MOVE
            } else if square.is_some() {
                DARK_SQUARE
            } else {
                LIGHT_SQUARE
            };

            let cell = Rect::new(
                area.x + column as u16 * width,
                area.y + row as u16 * height,
                width,
                height,
            );
            buffer.set_style(cell, Style::new().bg(background));

            let Some(square) = square else {
                continue;
            };
            if height > 1 {
                let style = Style::new().fg(SQUARE_NUMBER);
                buffer.set_string(cell.x, cell.y, square.to_string(), style);
            }
            match game.piece_at(square) {
                Some(piece) => draw_piece(buffer, cell, piece),
                None if destinations.contains(&square) => {
                    let style = Style::new().fg(SQUARE_NUMBER);
                    buffer.set_string(cell.x + width / 2, cell.y + height / 2, "•", style);
                }
                None => {}
            }
        }
    }
}

fn piece_color(piece: Piece) -> Color {
    if piece.player == HUMAN {
        BLACK_PIECE
    } else {
        RED_PIECE
    }
}

fn draw_piece(buffer: &mut Buffer, cell: Rect, piece: Piece) {
    let style = Style::new().fg(piece_color(piece)).bold();
    let center = (cell.x + cell.width / 2, cell.y + cell.height / 2);

    if cell.height < 3 {
        let symbol = if piece.is_king { "♛" } else { "●" };
        buffer.set_string(center.0, center.1, symbol, style);
        return;
    }

    buffer.set_string(center.0 - 1, center.1 - 1, "▄▄▄", style);
    buffer.set_string(center.0 - 2, center.1, "█████", style);
    buffer.set_string(center.0 - 1, center.1 + 1, "▀▀▀", style);
    if piece.is_king {
        let crown = Style::new().fg(CROWN).bg(piece_color(piece)).bold();
        buffer.set_string(center.0, center.1, "♛", crown);
    }
}

fn draw_panel(frame: &mut Frame, area: Rect, game: &Game) {
    let block = Block::bordered().title(format!(" Singleplayer · {} ", game.difficulty().label()));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [status_area, history_area, help_area] = Layout::vertical([
        Constraint::Length(7),
        Constraint::Fill(1),
        Constraint::Length(4),
    ])
    .areas(inner);

    let count = |human: bool| {
        Square::iter()
            .filter_map(|square| game.piece_at(square))
            .filter(|piece| (piece.player == HUMAN) == human)
            .count()
    };
    let mut status = Text::from(vec![
        Line::from(format!("You (black):    {:>2} pieces", count(true))),
        Line::from(format!("Computer (red): {:>2} pieces", count(false))),
        Line::default(),
        Line::from(status_message(game)).bold(),
    ]);
    if let Some(notice) = game.notice() {
        status.push_line(Line::from(notice).yellow());
    } else if game.must_capture() {
        status.push_line(Line::from("You must capture.").yellow());
    }
    frame.render_widget(
        Paragraph::new(status).wrap(Wrap { trim: true }),
        status_area,
    );

    let history: Vec<Line> = game
        .history()
        .chunks(2)
        .enumerate()
        .map(|(index, turns)| {
            let turns: Vec<String> = turns.iter().map(ToString::to_string).collect();
            Line::from(format!("{:>2}. {}", index + 1, turns.join("  ")))
        })
        .collect();
    // Keep the most recent turns in view.
    let visible = usize::from(history_area.height.saturating_sub(1));
    let skipped = history.len().saturating_sub(visible);
    let history = Paragraph::new(history.into_iter().skip(skipped).collect::<Vec<_>>())
        .block(Block::new().title("Turns".underlined()));
    frame.render_widget(history, history_area);

    let help = Paragraph::new(vec![
        Line::from("Arrows/hjkl/wasd  move"),
        Line::from("Enter/Space       select"),
        Line::from("Esc               deselect"),
        Line::from("q                 leave game"),
    ])
    .dim();
    frame.render_widget(help, help_area);
}

fn status_message(game: &Game) -> &'static str {
    match game.status() {
        BoardStatus::OnGoing if game.is_computer_thinking() => "Computer is thinking…",
        BoardStatus::OnGoing => "Your turn",
        BoardStatus::Complete { winner } if winner == HUMAN => "You win!",
        BoardStatus::Complete { .. } => "The computer wins.",
        BoardStatus::Draw { reason } => match reason {
            DrawReason::MoveLimit => "Draw: move limit reached",
            DrawReason::Repetition => "Draw: repeated position",
            DrawReason::Agreement => "Draw by agreement",
        },
    }
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;

    fn render(app: &App, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let buffer = terminal.backend().buffer();
        buffer
            .content()
            .chunks(usize::from(width))
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn game() -> App {
        let mut app = App::default();
        app.screen = Screen::Game {
            game: Box::new(Game::new(Difficulty::Medium)),
            confirming_leave: false,
        };
        app
    }

    #[test]
    fn the_leave_confirmation_is_drawn_over_the_game() {
        let mut app = game();
        if let Screen::Game {
            confirming_leave, ..
        } = &mut app.screen
        {
            *confirming_leave = true;
        }

        for (width, height) in [(40, 10), (56, 18), (120, 40)] {
            let screen = render(&app, width, height);

            assert!(screen.contains("Leave game?"), "{screen}");
            assert!(screen.contains("y leave · n stay"), "{screen}");
        }
    }

    #[test]
    fn the_game_fits_common_terminal_sizes() {
        for (width, height) in [(56, 18), (80, 24), (120, 40)] {
            let screen = render(&game(), width, height);

            assert!(screen.contains("Your turn"), "{screen}");
            assert!(screen.contains("leave game"), "{screen}");
        }
    }

    #[test]
    fn a_tiny_terminal_asks_to_be_enlarged() {
        assert!(render(&game(), 40, 10).contains("Enlarge"));
    }

    #[test]
    fn the_menu_lists_both_modes() {
        let screen = render(&App::default(), 80, 24);

        assert!(screen.contains("Singleplayer"));
        assert!(screen.contains("Multiplayer (coming soon)"));
    }
}
