use std::io;
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::game::{Difficulty, Game};
use crate::ui;

// How often to check on the computer while waiting for input.
const TICK: Duration = Duration::from_millis(50);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MainMenuItem {
    Singleplayer,
    Multiplayer,
    Quit,
}

impl MainMenuItem {
    pub const ALL: [MainMenuItem; 3] = [Self::Singleplayer, Self::Multiplayer, Self::Quit];
}

pub enum Screen {
    MainMenu {
        selected: usize,
    },
    DifficultyMenu {
        selected: usize,
    },
    Game {
        game: Box<Game>,
        confirming_leave: bool,
    },
}

pub struct App {
    pub screen: Screen,
    running: bool,
}

impl Default for App {
    fn default() -> Self {
        App {
            screen: Screen::MainMenu { selected: 0 },
            running: true,
        }
    }
}

impl App {
    pub fn run(mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        while self.running {
            terminal.draw(|frame| ui::draw(frame, &self))?;

            if event::poll(TICK)?
                && let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                self.handle_key(key);
            }

            if let Screen::Game { game, .. } = &mut self.screen {
                game.tick();
            }
        }
        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) {
        let ctrl_c =
            key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
        // In a game, q asks to go back to the menu instead.
        let quit_key =
            key.code == KeyCode::Char('q') && !matches!(self.screen, Screen::Game { .. });
        if ctrl_c || quit_key {
            self.running = false;
            return;
        }

        match self.screen {
            Screen::MainMenu { selected } => self.handle_main_menu_key(key.code, selected),
            Screen::DifficultyMenu { selected } => {
                self.handle_difficulty_menu_key(key.code, selected);
            }
            Screen::Game {
                confirming_leave: true,
                ..
            } => self.handle_leave_confirmation_key(key.code),
            Screen::Game { .. } => self.handle_game_key(key.code),
        }
    }

    fn handle_main_menu_key(&mut self, code: KeyCode, selected: usize) {
        match code {
            KeyCode::Up | KeyCode::Char('k' | 'w') => {
                let selected = previous(selected, MainMenuItem::ALL.len());
                self.screen = Screen::MainMenu { selected };
            }
            KeyCode::Down | KeyCode::Char('j' | 's') => {
                let selected = next(selected, MainMenuItem::ALL.len());
                self.screen = Screen::MainMenu { selected };
            }
            KeyCode::Enter | KeyCode::Char(' ') => match MainMenuItem::ALL[selected] {
                MainMenuItem::Singleplayer => {
                    self.screen = Screen::DifficultyMenu { selected: 0 };
                }
                // Not available yet.
                MainMenuItem::Multiplayer => {}
                MainMenuItem::Quit => self.running = false,
            },
            _ => {}
        }
    }

    fn handle_difficulty_menu_key(&mut self, code: KeyCode, selected: usize) {
        match code {
            KeyCode::Up | KeyCode::Char('k' | 'w') => {
                let selected = previous(selected, Difficulty::ALL.len());
                self.screen = Screen::DifficultyMenu { selected };
            }
            KeyCode::Down | KeyCode::Char('j' | 's') => {
                let selected = next(selected, Difficulty::ALL.len());
                self.screen = Screen::DifficultyMenu { selected };
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                let game = Game::new(Difficulty::ALL[selected]);
                self.screen = Screen::Game {
                    game: Box::new(game),
                    confirming_leave: false,
                };
            }
            KeyCode::Esc => self.screen = Screen::MainMenu { selected: 0 },
            _ => {}
        }
    }

    fn handle_game_key(&mut self, code: KeyCode) {
        let Screen::Game {
            game,
            confirming_leave,
        } = &mut self.screen
        else {
            return;
        };
        match code {
            KeyCode::Up | KeyCode::Char('k' | 'w') => game.move_cursor(-1, 0),
            KeyCode::Down | KeyCode::Char('j' | 's') => game.move_cursor(1, 0),
            KeyCode::Left | KeyCode::Char('h' | 'a') => game.move_cursor(0, -1),
            KeyCode::Right | KeyCode::Char('l' | 'd') => game.move_cursor(0, 1),
            KeyCode::Enter | KeyCode::Char(' ') => game.activate(),
            KeyCode::Esc => game.cancel(),
            KeyCode::Char('q') => *confirming_leave = true,
            _ => {}
        }
    }

    fn handle_leave_confirmation_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('y') => self.screen = Screen::MainMenu { selected: 0 },
            KeyCode::Char('n') | KeyCode::Esc => {
                if let Screen::Game {
                    confirming_leave, ..
                } = &mut self.screen
                {
                    *confirming_leave = false;
                }
            }
            _ => {}
        }
    }
}

fn previous(index: usize, len: usize) -> usize {
    (index + len - 1) % len
}

fn next(index: usize, len: usize) -> usize {
    (index + 1) % len
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(app: &mut App, code: KeyCode) {
        app.handle_key(KeyEvent::from(code));
    }

    #[test]
    fn menus_lead_to_a_game_of_the_chosen_difficulty() {
        for (index, difficulty) in Difficulty::ALL.into_iter().enumerate() {
            let mut app = App::default();
            press(&mut app, KeyCode::Enter);
            for _ in 0..index {
                press(&mut app, KeyCode::Down);
            }
            press(&mut app, KeyCode::Enter);

            assert!(
                matches!(&app.screen, Screen::Game { game, .. } if game.difficulty() == difficulty)
            );
        }
    }

    #[test]
    fn leaving_a_game_needs_confirmation() {
        let mut app = App::default();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);

        for stay in [KeyCode::Char('n'), KeyCode::Esc] {
            press(&mut app, KeyCode::Char('q'));
            assert!(matches!(
                app.screen,
                Screen::Game {
                    confirming_leave: true,
                    ..
                }
            ));

            press(&mut app, stay);
            assert!(matches!(
                app.screen,
                Screen::Game {
                    confirming_leave: false,
                    ..
                }
            ));
        }

        press(&mut app, KeyCode::Char('q'));
        press(&mut app, KeyCode::Char('y'));

        assert!(matches!(app.screen, Screen::MainMenu { .. }));
        assert!(app.running);
    }

    #[test]
    fn multiplayer_is_not_available_yet() {
        let mut app = App::default();
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);

        assert!(matches!(app.screen, Screen::MainMenu { selected: 1 }));
        assert!(app.running);
    }
}
