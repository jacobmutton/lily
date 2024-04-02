use playback::get_tags;
use std::str::FromStr;
use crossterm::event::KeyEvent;
use ratatui::widgets::TableState;
use std::io;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, RwLock};

use ratatui::{
    DefaultTerminal, Frame,
};

use crate::actions::actions::{Action, InputMode};
use crate::config::config::Config;
use crate::metadata::metadata::MusicMetadata;
use crate::ui::ui::{render_ui, LilyLogo, Size};
use crate::{info, playback};

#[derive(Debug)]
pub enum Sorted {
    Title,
    Album,
    Artist,
    Genre,
    None,
}

pub struct App {
    pub exit: bool,
    pub muted: bool,
    pub paused: bool,
    pub looping: bool,
    pub skip_song: bool,
    pub seek_to: f64,
    pub volume: u8,
    pub current_song: MusicMetadata,
    pub src_sorted_state: Sorted,
    pub queue_list: Arc<RwLock<VecDeque<MusicMetadata>>>,
    pub file_list: Vec<MusicMetadata>,
    pub filtered_file_list: Vec<MusicMetadata>,
    pub selected_table_index: TableState,
    pub selected_queue_index: TableState,
    pub config: Config,
    pub input: String,
    pub character_index: usize,
    pub input_mode: InputMode,
    pub auto_playback: bool,
}

impl Default for App {
    fn default() -> Self {
        let config: Config = Config::load_configuration();
        let mut table_state = TableState::new();
        let mut queue_table_state = TableState::new();
        table_state.select(Some(0));
        queue_table_state.select(Some(0));

        Self {
            exit: false,
            muted: false,
            paused: false,
            looping: false,
            skip_song: false,
            auto_playback: false,
            seek_to: 0.0,
            volume: 100,
            current_song: MusicMetadata::default(),
            file_list: Vec::default(),
            filtered_file_list: Vec::default(),
            src_sorted_state: Sorted::None,
            selected_table_index: table_state,
            selected_queue_index: queue_table_state,
            config,
            queue_list: Arc::new(RwLock::new(VecDeque::new())),
            input: "".to_string(),
            input_mode: InputMode::Splash,
            character_index: 0,
        }
    }
}

impl App {
    pub fn load_file_list(&mut self) {
        let raw_file_list = std::fs::read_dir(format!("{}", self.config.application.src_dir))
            .expect(format!("There was an error reading your src directory: {}", self.config.application.src_dir).as_str())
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
        self.file_list = parse_file_list(raw_file_list, &self.config);
        self.filtered_file_list = self.file_list.clone();
    }
}

fn parse_file_list(file_list: Vec<String>, config: &Config) -> Vec<MusicMetadata> {
    let mut parsed_file_list = Vec::default();

    for item in file_list.iter() {
        let path = PathBuf::from_str(format!("{}/{}", config.application.src_dir, item).as_str()).unwrap();
        parsed_file_list.push(get_tags(&path));
    }

    parsed_file_list
}

impl App {
    pub fn run(&mut self, terminal: &mut DefaultTerminal, rx: mpsc::Receiver<playback::Event>, app_state: Arc<RwLock<App>>) -> io::Result<()> {
        while !self.exit {
            match rx.recv().expect("There was an err recv") {
                playback::Event::Input(key_event) => self.handle_key_event(key_event, app_state.clone()),
                playback::Event::SetMusicState(music_state) => {
                    self.current_song.duration = music_state.duration;
                    self.current_song.current_time = music_state.current_time;
                },
                playback::Event::SetMusicMetadata(music_metadata) => {
                    self.current_song = music_metadata;
                }
            }
            terminal.draw(|frame| self.draw(frame, app_state.clone()))?;
        }
        Ok(())
    }

    fn draw(&mut self, frame: &mut Frame, app_state: Arc<RwLock<App>>) {

        match self.input_mode {
            InputMode::Splash => {
                let width = frame.size().width;
                let size: Size = {
                    if width > 100 {
                        Size::Regular
                    } else {
                        Size::Small
                    }
                };
                frame.render_widget(LilyLogo::new(size), frame.area())
            },
            _ => {render_ui(frame, self, app_state)}
        }
    }

    fn handle_key_event(&mut self, key_event: KeyEvent, app_state: Arc<RwLock<App>>) {
        info!(format!("Key {:?} pressed", key_event).to_string());
        Action::handle_action(self, key_event, app_state);
    }
}

