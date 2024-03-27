/* TODO
*
*
* Read song metadata (BULK)
* update notification with metadata
* Render file list with metadata
* Render notification with song metadata
* Reset Now Playing information
* Allow switching between the panes for pane specific actions
* Highlight the currently active pane with a colored border
* Telescope-style search for songs? (fuzzy, by name, author, or genres)
* Fix volume control - should modify app not sink
* 
* BUG
* Higher pitched audio?
*
*/

mod cli;
mod output;
mod simple;
mod playback;

use ratatui::style::{Color, Style};
use ratatui::text::Span;
use std::collections::VecDeque;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, RwLock};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::widgets::{Borders, Padding};

use std::{cmp, env, io, thread};

use serde::Deserialize;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    symbols::border,
    text::Line,
    widgets::{Block, Paragraph, Widget},
    DefaultTerminal, Frame,
};

#[derive(Clone, Debug, Default)]
pub struct Song {
    pub path: PathBuf,
    pub duration: f64,
    pub current_time: f64,
}

#[derive(Debug)]
pub struct App {
    pub exit: bool,
    pub muted: bool,
    pub paused: bool,
    pub looping: bool,
    pub volume: u8,
    pub current_song: Song,
    pub file_list: Vec<String>,
    pub selected_index: usize,
}

#[derive(Debug, Default)]
pub struct AppState {
    pub exit: bool,
    pub muted: bool,
    pub paused: bool,
    pub looping: bool,
    pub volume: u8,
    pub current_song: Song,
    pub queue_list: Arc<RwLock<VecDeque<String>>>,
}

#[derive(Deserialize)]
struct Config {
    application: AppConfig,
}

#[derive(Deserialize)]
struct AppConfig {
    src_dir: String,
}

impl Default for App {
    fn default() -> Self {
        let current_dir = env::current_dir().expect("There was an error getting the current dir");
        let mut file = File::open(format!("{}/config.toml", current_dir.display())).expect(format!("Expecting config.toml in root. Looking: {}/config.toml", current_dir.display()).as_str());
        let mut contents = String::new();
        file.read_to_string(&mut contents).unwrap();

        let config: Config = toml::from_str(&contents).unwrap();

        let file_list = std::fs::read_dir(format!("{}", config.application.src_dir))
            .expect(format!("There was an error reading your src directory: {}", config.application.src_dir).as_str())
            .filter_map(|entry| {
                entry.ok().and_then(|e| {
                    if e.file_type().ok()?.is_file() {
                        Some(e.file_name().to_string_lossy().to_string())
                    } else {
                        None
                    }
                })
            })
            .collect();

        Self {
            exit: false,
            muted: false,
            paused: false,
            looping: false,
            volume: 100,
            current_song: Song::default(),
            file_list,
            selected_index: 0
        }
    }
}

impl App {
    pub fn run(&mut self, terminal: &mut DefaultTerminal, rx: mpsc::Receiver<playback::Event>, app_state: Arc<RwLock<AppState>>) -> io::Result<()> {
        let song_meta: Song = Song {
            path: PathBuf::new(),
            duration: -1.0,
            current_time: -1.0,
        };

        self.current_song = song_meta;

        while !self.exit {
            match rx.recv().expect("There was an err recv") {
                playback::Event::Input(key_event) => self.handle_key_event(key_event, app_state.clone()),
                playback::Event::SetMusicState(music_state) => {
                    self.current_song.path = music_state.path;
                    self.current_song.duration = music_state.duration;
                    self.current_song.current_time = music_state.current_time;
                },
                playback::Event::SetSongCurrentTime(time) => self.current_song.current_time = time,
            }
            terminal.draw(|frame| self.draw(frame, app_state.clone()))?;
        }
        Ok(())
    }

    fn draw(&self, frame: &mut Frame, app_state: Arc<RwLock<AppState>>) {
        let outer_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(vec![
                Constraint::Percentage(33),
                Constraint::Percentage(67),
            ])
            .split(frame.area());

        let inner_layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![
                Constraint::Percentage(67),
                Constraint::Percentage(33),
            ])
            .split(outer_layout[1]);
        let now_playing_layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![
                Constraint::Percentage(80),
                Constraint::Percentage(10),
                Constraint::Percentage(10),
            ])
            .split(inner_layout[1]);

        //frame.render_widget(self, frame.area());

        let text_width = outer_layout[0].width.into();
        let file_list: Vec<Line> = self.file_list.iter().enumerate()
            .map(|(i, file)| {
                if i == self.selected_index {
                    Line::from(vec![Span::styled(
                        format!(" > {:text_width$}", file),
                        Style::default().bg(Color::Indexed(1)),
                    )])
                } else {
                    Line::from(format!(" > {}", file))
                }
            })
            .collect();

        frame.render_widget(
            Paragraph::new(file_list)
                .block(
                    Block::new()
                        .borders(Borders::ALL)
                        .title_top(Line::from(" Library ".bold()))
                ),
            outer_layout[0]);

        let queue_list: String = app_state.read().expect("There was aproblem reading the q list").queue_list.read().expect("therew as a probem reading q list 2").iter().enumerate()
            .map(|(_i, file)| {
                format!(" > {}\n", file)
        })
        .collect();

        frame.render_widget(
            Paragraph::new(queue_list)
                .block(
                    Block::new()
                        .borders(Borders::ALL)
                        .title_top(Line::from(" Queue ".bold()))
                ),
            inner_layout[0]);

        frame.render_widget(
            Paragraph::new("")
                .block(
                    Block::new()
                        .borders(Borders::ALL)
                        .title_top(Line::from(" Now Playing ".bold()))
                ),
            inner_layout[1],
        );

        frame.render_widget(
            Paragraph::new(output::get_formatted_song_metadata(&self.current_song))
                .block(Block::new().padding(Padding::new(2, 0, 1, 0))),
            now_playing_layout[0],
        );

        frame.render_widget(
            Paragraph::new(Line::from(format!("Muted: {}, Volume: {}, Looping: {}", self.muted, self.volume, self.looping)))
                .block(
                    Block::new().padding(Padding::new(2, 0, 0, 1))
                ),
            now_playing_layout[1],
        );

        frame.render_widget(
            Paragraph::new(output::render_progress_bar(&self.current_song, inner_layout[1].width - 4))
                .block(
                    Block::new().padding(Padding::new(2, 0, 0, 1))
                ),
            now_playing_layout[2],
        );
    }

    fn handle_key_event(&mut self, key_event: KeyEvent, app_state: Arc<RwLock<AppState>>) {
        match key_event.code {
            KeyCode::Char('q') => self.exit(),
            KeyCode::Char(' ') => self.toggle_pause(app_state),
            KeyCode::Char('r') => self.refresh_file_list(),
            KeyCode::Char('m') => self.toggle_mute(app_state),
            KeyCode::Char('d') => self.volume_down(app_state),
            KeyCode::Char('u') => self.volume_up(app_state),
            KeyCode::Char('l') => self.toggle_looping(app_state),
            KeyCode::Char('j') => {
                if self.selected_index < self.file_list.len().saturating_sub(1) {
                    self.selected_index += 1;
                }
            },
            KeyCode::Char('k') => {
                if self.selected_index > 0 {
                    self.selected_index -= 1;
                }
            },
            KeyCode::Enter => {
                app_state.read().unwrap().queue_list.write().unwrap().push_back(self.file_list[self.selected_index].clone())
            },
            _ => {}
        }
    }

    fn exit(&mut self) {
        self.exit = true;
    }

    fn toggle_pause(&mut self, app_state: Arc<RwLock<AppState>>) {
        self.paused = !self.paused;
        app_state.write().unwrap().paused = self.paused;
    }

    fn volume_down(&mut self, app_state: Arc<RwLock<AppState>>) {
        self.volume = cmp::max(self.volume - 10, 10);
        app_state.write().unwrap().volume = self.volume;
    }

    fn volume_up(&mut self, app_state: Arc<RwLock<AppState>>) {
        self.volume = cmp::min(self.volume + 10, 100);
        app_state.write().unwrap().volume = self.volume;
    }

    fn toggle_mute(&mut self, app_state: Arc<RwLock<AppState>>) {
        self.muted = !self.muted;
        app_state.write().unwrap().muted = self.muted;
    }

    fn toggle_looping(&mut self, app_state: Arc<RwLock<AppState>>) {
        self.looping = !self.looping;
        app_state.write().unwrap().looping = self.looping;
    }

    fn refresh_file_list(&mut self) {
        let current_dir = env::current_dir().expect("There was an error getting the current dir");
        let mut file = File::open(format!("{}/config.toml", current_dir.display())).expect(format!("Expecting config.toml in root. Looking: {}/config.toml", current_dir.display()).as_str());
        let mut contents = String::new();
        file.read_to_string(&mut contents).unwrap();

        let config: Config = toml::from_str(&contents).unwrap();

        let file_list = std::fs::read_dir(format!("{}", config.application.src_dir))
            .expect(format!("There was an error reading your src directory: {}", config.application.src_dir).as_str())
            .filter_map(|entry| {
                entry.ok().and_then(|e| {
                    if e.file_type().ok()?.is_file() {
                        Some(e.file_name().to_string_lossy().to_string())
                    } else {
                        None
                    }
                })
            })
            .collect();

        self.file_list = file_list
    }
}

impl Widget for &App {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let title = Line::from(" Lily Music Player ".bold());
        let instructions = Line::from(vec![
            " Seek Forward/Back".into(),
            "<H/L>".blue().bold(),
            " Mute".into(),
            "<M>".blue().bold(),
            " Volume Down/Up".into(),
            "<J/K>".blue().bold(),
            " Pause/Unpause".into(),
            "<Space>".blue().bold(),
            " Quit ".into(),
            "<Q> ".blue().bold(),
        ]);

        let block = Block::bordered()
            .title(title.centered())
            .title_bottom(instructions.centered())
            .border_set(border::THICK);

        Paragraph::new(vec![Line::raw("test"), Line::raw("test2")])
            .block(block)
            .render(area, buf);
    }
}

fn main() {
    let (event_tx, event_rx) = mpsc::channel::<playback::Event>();

    let app = AppState::default();
    let app_ref = Arc::new(RwLock::new(app));

    let tx_to_input_events = event_tx.clone();
    thread::spawn(move || {
        loop {
            match crossterm::event::read().unwrap() {
                crossterm::event::Event::Key(key_event) => tx_to_input_events.send(playback::Event::Input(key_event)).expect("THERE WAS A PROBLEM SENDING SOMETHING"),
                _ => {}
            }
    }
    });

    let app_ref_clone_playback = Arc::clone(&app_ref);
    thread::spawn(move || {
        playback::start_playing(event_tx.clone(), app_ref_clone_playback);
    });

    let mut terminal = ratatui::init();

    let app_ref_clone_tui = Arc::clone(&app_ref);
    let _app_result = App::default().run(&mut terminal, event_rx, app_ref_clone_tui);

    ratatui::restore();
}

