//! A single player game: the board, what the player has selected and the computer opponent.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use checke_rs::ai::Ai;
use checke_rs::board::{Board, BoardStatus, Piece, Player};
use checke_rs::position::Square;
use checke_rs::turn::Turn;

/// The side played by the person at the keyboard. Black moves first.
pub const HUMAN: Player = Player::Black;

// Without a pause, quick replies are too sudden to follow.
const MIN_THINKING_TIME: Duration = Duration::from_millis(600);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Self::Easy, Self::Medium, Self::Hard];

    pub fn label(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Medium => "Medium",
            Self::Hard => "Hard",
        }
    }

    // The number of turns, counting both players, the computer looks ahead.
    fn lookahead(self) -> u8 {
        match self {
            Self::Easy => 1,
            Self::Medium => 5,
            Self::Hard => 10,
        }
    }
}

/// A position on the board as drawn, with (0, 0) in the top left corner.
///
/// The board is drawn rotated half a turn from the engine's numbering, so that the human's pieces
/// are at the bottom.
pub type Cell = (usize, usize);

pub fn square_at((row, column): Cell) -> Option<Square> {
    Square::iter().find(|square| cell_of(*square) == (row, column))
}

pub fn cell_of(square: Square) -> Cell {
    (7 - square.row(), 7 - square.column())
}

pub struct Game {
    board: Board,
    difficulty: Difficulty,
    cursor: Cell,
    // The squares chosen for the turn being entered: the piece, then each square it moves to.
    path: Vec<Square>,
    computer: Option<Receiver<Option<Turn>>>,
    notice: Option<&'static str>,
}

impl Game {
    pub fn new(difficulty: Difficulty) -> Self {
        Self::with_board(Board::default(), difficulty)
    }

    // The board must have the human to move.
    fn with_board(board: Board, difficulty: Difficulty) -> Self {
        Game {
            board,
            difficulty,
            cursor: cell_of(Square::Eleven),
            path: Vec::new(),
            computer: None,
            notice: None,
        }
    }

    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }

    pub fn cursor(&self) -> Cell {
        self.cursor
    }

    pub fn status(&self) -> BoardStatus {
        self.board.status()
    }

    pub fn history(&self) -> &[Turn] {
        self.board.turn_history()
    }

    pub fn notice(&self) -> Option<&'static str> {
        self.notice
    }

    pub fn is_computer_thinking(&self) -> bool {
        self.computer.is_some()
    }

    /// The square of the piece being moved, part way through a multi-jump or not.
    pub fn selected(&self) -> Option<Square> {
        self.path.last().copied()
    }

    /// Whether the human is obliged to capture this turn.
    pub fn must_capture(&self) -> bool {
        !self.is_computer_thinking()
            && self
                .board
                .legal_turns()
                .iter()
                .any(|turn| turn.moves()[0].capture().is_some())
    }

    /// The pieces to draw, including the jumps already made in an unfinished turn.
    pub fn piece_at(&self, square: Square) -> Option<Piece> {
        let mut location = square;
        // Walk the entered jumps backwards to find what, if anything, is now on the square.
        for jump in self.path.windows(2).rev() {
            let (from, to) = (jump[0], jump[1]);
            let captured = checke_rs::position::Move::from_squares(from, to).capture();
            if location == to {
                location = from;
            } else if location == from || Some(location) == captured {
                return None;
            }
        }
        self.board.current_state().piece_at(location)
    }

    /// Where the selected piece can move to next.
    pub fn destinations(&self) -> Vec<Square> {
        if self.path.is_empty() {
            return Vec::new();
        }
        self.matching_turns()
            .iter()
            .filter_map(|turn| turn.moves().get(self.path.len() - 1))
            .map(|m| m.destination())
            .collect()
    }

    // The legal turns that start the way the entered path does.
    fn matching_turns(&self) -> Vec<Turn> {
        let mut turns = self.board.legal_turns();
        if let Some((source, landings)) = self.path.split_first() {
            turns.retain(|turn| {
                let moves = turn.moves();
                moves[0].source() == *source
                    && moves.len() >= landings.len()
                    && moves
                        .iter()
                        .zip(landings)
                        .all(|(m, landing)| m.destination() == *landing)
            });
        }
        turns
    }

    pub fn move_cursor(&mut self, rows: isize, columns: isize) {
        let (row, column) = self.cursor;
        self.cursor = (
            row.saturating_add_signed(rows).min(7),
            column.saturating_add_signed(columns).min(7),
        );
    }

    /// Selects the piece under the cursor, or moves the selected piece there.
    pub fn activate(&mut self) {
        if self.is_computer_thinking() || self.status() != BoardStatus::OnGoing {
            return;
        }
        self.notice = None;
        let Some(square) = square_at(self.cursor) else {
            return;
        };

        if self.destinations().contains(&square) {
            self.path.push(square);
            self.finish_turn_if_complete();
        } else if self.path.len() > 1 {
            self.notice = Some("Finish the jump, or press Esc to start over.");
        } else if self.path.first() == Some(&square) {
            self.path.clear();
        } else if self.piece_at(square).is_some_and(|p| p.player == HUMAN) {
            self.select(square);
        } else if !self.path.is_empty() {
            self.notice = Some("That piece can't move there.");
        }
    }

    fn select(&mut self, square: Square) {
        let movable = self
            .board
            .legal_turns()
            .iter()
            .any(|turn| turn.moves()[0].source() == square);
        if movable {
            self.path = vec![square];
        } else if self.must_capture() {
            self.notice = Some("A capture is available and must be taken.");
        } else {
            self.notice = Some("That piece has no moves.");
        }
    }

    fn finish_turn_if_complete(&mut self) {
        let complete = self
            .matching_turns()
            .into_iter()
            .find(|turn| turn.moves().len() == self.path.len() - 1);
        if let Some(turn) = complete {
            self.path.clear();
            self.play(turn);
            if self.status() == BoardStatus::OnGoing {
                self.start_computer_turn();
            }
        }
    }

    pub fn cancel(&mut self) {
        self.path.clear();
        self.notice = None;
    }

    fn play(&mut self, turn: Turn) {
        self.board
            .push_turn(turn)
            .expect("turns taken from the engine are legal");
    }

    // The search runs on its own thread to keep the interface responsive. Dropping the game drops
    // the receiver, which discards the result of a search that is no longer wanted.
    fn start_computer_turn(&mut self) {
        let (sender, receiver) = mpsc::channel();
        let board = self.board.clone();
        let ai = Ai::new(self.difficulty.lookahead());
        thread::spawn(move || {
            let started = Instant::now();
            let turn = ai.best_turn(&board);
            thread::sleep(MIN_THINKING_TIME.saturating_sub(started.elapsed()));
            // Fails only if the game was abandoned.
            let _ = sender.send(turn);
        });
        self.computer = Some(receiver);
    }

    /// Plays the computer's turn once it has been chosen.
    pub fn tick(&mut self) {
        let Some(receiver) = &self.computer else {
            return;
        };
        match receiver.try_recv() {
            Ok(turn) => {
                self.computer = None;
                if let Some(turn) = turn {
                    self.play(turn);
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.computer = None;
                self.notice = Some("The computer failed. Press q to leave.");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use checke_rs::board::BoardBuilder;

    use super::*;

    fn choose(game: &mut Game, square: Square) {
        game.cursor = cell_of(square);
        game.activate();
    }

    fn wait_for_computer(game: &mut Game) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while game.is_computer_thinking() {
            assert!(Instant::now() < deadline, "the computer took too long");
            thread::sleep(Duration::from_millis(10));
            game.tick();
        }
    }

    fn double_jump() -> Game {
        let board = BoardBuilder::default()
            .piece(Player::Black, Square::One)
            .piece(Player::Red, Square::Six)
            .piece(Player::Red, Square::Fifteen)
            .piece(Player::Red, Square::ThirtyTwo)
            .build()
            .unwrap();
        Game::with_board(board, Difficulty::Easy)
    }

    #[test]
    fn every_square_maps_to_a_cell_and_back() {
        for square in Square::iter() {
            assert_eq!(square_at(cell_of(square)), Some(square));
        }
        assert_eq!(square_at((0, 0)), None);
    }

    #[test]
    fn the_human_starts_at_the_bottom() {
        for square in Square::iter() {
            let piece = Game::new(Difficulty::Easy).piece_at(square);
            if piece.is_some_and(|p| p.player == HUMAN) {
                assert!(cell_of(square).0 >= 5);
            }
        }
    }

    #[test]
    fn the_computer_replies_to_a_turn() {
        let mut game = Game::new(Difficulty::Easy);
        choose(&mut game, Square::Eleven);
        choose(&mut game, Square::Fifteen);
        assert!(game.is_computer_thinking());

        wait_for_computer(&mut game);

        assert_eq!(game.history().len(), 2);
        assert_eq!(game.board.current_state().current_player(), HUMAN);
    }

    #[test]
    fn a_multi_jump_is_entered_one_jump_at_a_time() {
        let mut game = double_jump();
        choose(&mut game, Square::One);
        assert_eq!(game.destinations(), [Square::Ten]);

        choose(&mut game, Square::Ten);

        assert!(game.history().is_empty());
        assert_eq!(game.piece_at(Square::One), None);
        assert_eq!(game.piece_at(Square::Six), None);
        assert!(
            game.piece_at(Square::Ten)
                .is_some_and(|p| p.player == HUMAN)
        );
        assert_eq!(game.destinations(), [Square::Nineteen]);

        choose(&mut game, Square::Nineteen);

        assert_eq!(game.history()[0].to_string(), "1x10,10x19");
    }

    #[test]
    fn an_unfinished_jump_can_be_started_over() {
        let mut game = double_jump();
        choose(&mut game, Square::One);
        choose(&mut game, Square::Ten);

        game.cancel();

        assert!(game.piece_at(Square::One).is_some());
        assert!(game.piece_at(Square::Six).is_some());
        assert_eq!(game.piece_at(Square::Ten), None);
    }

    #[test]
    fn a_piece_that_cannot_capture_is_not_selected_when_a_capture_exists() {
        let board = BoardBuilder::default()
            .piece(Player::Black, Square::One)
            .piece(Player::Black, Square::Four)
            .piece(Player::Red, Square::Six)
            .build()
            .unwrap();
        let mut game = Game::with_board(board, Difficulty::Easy);

        choose(&mut game, Square::Four);

        assert_eq!(game.selected(), None);
        assert!(game.notice().is_some());
    }
}
