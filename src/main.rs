/* TODO
*
* Add a logfile
* Press I on a song to show more information
* Telescope-style search for songs? (fuzzy, by name, author, or genres)
* 
* BUG
* Higher pitched audio?
*
*/

mod cli;
mod output;
mod simple;
mod playback;

use playback::get_tags;
use ratatui::style::{Color, Style};
use ratatui::text::Span;
use std::collections::VecDeque;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::{mpsc, Arc, RwLock};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::widgets::{Borders, Padding, Row, Table, TableState};

use std::{cmp, env, io, thread};

const APPLICATION_NAME: &str = "Lily";

use serde::Deserialize;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    symbols::border,
    text::Line,
    widgets::{Block, Paragraph, Widget},
    DefaultTerminal, Frame,
};

#[derive(Debug)]
enum Sorted {
    Title,
    Album,
    Artist,
    None,
}

#[derive(Clone, Debug, Default)]
pub struct MusicMetadata {
    pub track_title: Option<String>,
    pub artist: Option<String>,
    pub track_number: Option<String>,
    pub album: Option<String>,
    pub disc_number: Option<String>,
    pub date: Option<String>,
    pub lyrics: Option<String>,
    pub path: PathBuf,
    pub duration: f64,
    pub current_time: f64,
}

#[derive(Debug, Deserialize)]
pub struct Config {
    application: AppConfig,
}

#[derive(Debug, Deserialize)]
pub struct AppConfig {
    src_dir: String,
}

#[derive(Debug)]
pub struct App {
    pub exit: bool,
    pub muted: bool,
    pub paused: bool,
    pub looping: bool,
    pub volume: u8,
    pub current_song: MusicMetadata,
    src_sorted_state: Sorted,
    pub queue_list: Arc<RwLock<VecDeque<MusicMetadata>>>,
    pub file_list: Vec<MusicMetadata>,
    pub selected_index: usize,
    pub selected_table_index: TableState,
    pub selected_queue_index: TableState,
    pub selected_pane: u8,
    pub config: Config
}

impl MusicMetadata {
    fn title_author(&self) -> (String, String, String, String) {
        let track_title = self.track_title.as_ref().unwrap_or(&"N/A".to_string()).to_string();
        let artist = self.artist.as_ref().unwrap_or(&"N/A".to_string()).to_string();
        let album = self.album.as_ref().unwrap_or(&"N/A".to_string()).to_string();
        let duration = self.duration.to_string();
        (track_title, artist, album, duration)  // Return as tuple
    }

    pub fn display(&self) -> String {
        format!(
            "Title: {}\n\
            Artist: {}\n\
            Track No: {}\n\
            Album: {}\n\
            Disc No: {}\n\
            Release Date: {}\n\
            Lyrics: {}\n",
            self.track_title.as_ref().unwrap_or(&"N/A".to_string()),
            self.artist.as_ref().unwrap_or(&"N/A".to_string()),
            self.track_number.as_ref().unwrap_or(&"N/A".to_string()),
            self.album.as_ref().unwrap_or(&"N/A".to_string()),
            self.disc_number.as_ref().unwrap_or(&"N/A".to_string()),
            self.date.as_ref().unwrap_or(&"N/A".to_string()),
            self.lyrics.as_ref().unwrap_or(&"N/A".to_string())
        )
    }
}

impl Default for App {
    fn default() -> Self {
        let current_dir = env::current_dir().expect("There was an error getting the current dir");
        let mut file = File::open(format!("{}/config.toml", current_dir.display())).expect(format!("Expecting config.toml in root. Looking: {}/config.toml", current_dir.display()).as_str());
        let mut contents = String::new();
        file.read_to_string(&mut contents).unwrap();

        let config: Config = toml::from_str(&contents).unwrap();
        let mut table_state = TableState::new();
        let mut queue_table_state = TableState::new();
        table_state.select(Some(0));
        queue_table_state.select(Some(0));

        Self {
            exit: false,
            muted: false,
            paused: false,
            looping: false,
            selected_pane: 0,
            volume: 100,
            current_song: MusicMetadata::default(),
            file_list: Vec::default(),
            src_sorted_state: Sorted::None,
            selected_index: 0,
            selected_table_index: table_state,
            selected_queue_index: queue_table_state,
            config,
            queue_list: Arc::new(RwLock::new(VecDeque::new()))
        }
    }
}

impl App {
    fn load_file_list(&mut self) {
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
        let outer_layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![
                Constraint::Percentage(60),
                Constraint::Percentage(40),
            ])
            .split(frame.area());

        let inner_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(vec![
                Constraint::Percentage(33),
                Constraint::Percentage(67),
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

        let src_list = self.file_list.iter().enumerate()
            .map(|(i, file)| {
                let (title, author, album, duration) = file.title_author();
                Row::new(
                    vec![
                        Span::styled(i.to_string(), Style::default()),
                        Span::styled(format!("{}", title), Style::default().fg(Color::White)),
                        Span::styled(format!("{}", author), Style::default().fg(Color::Indexed(244))),
                        Span::styled(format!("{}", album), Style::default().fg(Color::Indexed(244))),
                        Span::styled(format!("{}", duration), Style::default().fg(Color::Indexed(244))),
                    ])

            });


        let file_list_widths = [
            Constraint::Percentage(5),
            Constraint::Percentage(50),
            Constraint::Percentage(20),
            Constraint::Percentage(20),
        ];

        let mut border_styling;

        if self.selected_pane == 0 {
            border_styling = Style::new().red();
        } else {
            border_styling = Style::default();
        }

        let mut title_selected_sorted_color = Color::default();
        let mut artist_selected_sorted_color = Color::default();
        let mut album_selected_sorted_color = Color::default();

        match self.src_sorted_state {
            Sorted::Title => title_selected_sorted_color = Color::Blue,
            Sorted::Artist => artist_selected_sorted_color = Color::Blue,
            Sorted::Album => album_selected_sorted_color = Color::Blue,
            _ => ()
        }

        let table = Table::new(src_list, file_list_widths)
            .column_spacing(1)
            .header(
                Row::new(vec![
                    Span::styled("#", Style::default()),
                    Span::styled("Title", Style::default().fg(title_selected_sorted_color)),
                    Span::styled("Artist", Style::default().fg(artist_selected_sorted_color)),
                    Span::styled("Album", Style::default().fg(album_selected_sorted_color)),
                    Span::styled("Duration", Style::default()),
                ])
                    .style(Style::new().bold())
                    .bottom_margin(1),
            )

                .block(
                    Block::new()
                        .borders(Borders::ALL)
                        .border_style(border_styling)
                        .title_top(Line::from(" Library ".bold()))
                )
                // This needs to be WAYYY lighter bro
            .row_highlight_style(Style::new().on_dark_gray())
            .highlight_symbol(" >");


        frame.render_stateful_widget(table, outer_layout[0], &mut self.selected_table_index);

        let queue_list = app_state
            .try_read()
            .map_or_else(
                |_| vec![Row::default()], // If app_state is None, return a default Row.
                |s| {
                    s.queue_list
                        .try_read()
                        .map_or_else(
                            |_| vec![Row::default()], // If queue_list is None, return a default Row.
                            |q| {
                                q.iter()
                                    .map(|file| {
                                        let (title, author, _album, _duration) = file.title_author();
                                        Row::new(vec![
                                            Span::styled(format!("{}", title), Style::default().fg(Color::White)),
                                            Span::styled(format!("{}", author), Style::default().fg(Color::Indexed(244))),
                                        ])
                                    })
                                    .collect() // Collect into a Vec<Row> to return
                            },
                        )
                },
            );

        let queue_list_widths = [
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ];


        if self.selected_pane == 1 {
            border_styling = Style::new().red();
        } else {
            border_styling = Style::default();
        }

        let table = Table::new(queue_list, queue_list_widths)
            .column_spacing(1)
            .header(
                Row::new(vec!["Next Up: "])
                    .style(Style::new().bold())
                    .bottom_margin(1),
            )
            .block(
                Block::new()
                    .borders(Borders::ALL)
                    .border_style(border_styling)
                    .title_top(Line::from(" Queue ".bold()))
            )
            .row_highlight_style(Style::new().reversed())
            .highlight_symbol(" >");

        frame.render_stateful_widget(
            table,
            inner_layout[0],
            &mut self.selected_queue_index
        );

        if self.selected_pane == 2 {
            border_styling = Style::new().red();
        } else {
            border_styling = Style::default();
        }

        frame.render_widget(
            Paragraph::new("")
                .block(
                    Block::new()
                        .borders(Borders::ALL)
                        .border_style(border_styling)
                        .title_top(Line::from(" Now Playing ".bold()))
                ),
            inner_layout[1],
        );

        frame.render_widget(
            Paragraph::new(self.current_song.display())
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

    fn handle_key_event(&mut self, key_event: KeyEvent, app_state: Arc<RwLock<App>>) {
        if self.selected_pane == 0 {
            match key_event.code {
                KeyCode::Char('q') => self.exit(),
                KeyCode::Char('r') => self.load_file_list(),
                KeyCode::Char('d') => if key_event.modifiers.contains(KeyModifiers::CONTROL) { self.selected_table_index.scroll_down_by(10) },
                KeyCode::Char('u') => if key_event.modifiers.contains(KeyModifiers::CONTROL) { self.selected_table_index.scroll_up_by(10) },
                KeyCode::Char('j') => self.selected_table_index.scroll_down_by(1),
                KeyCode::Char('k') => self.selected_table_index.scroll_up_by(1),
                KeyCode::Char('s') => self.sort_file_list(),
                KeyCode::Tab => self.next_pane(),
                KeyCode::Enter => {
                    app_state.read().unwrap().queue_list.write().unwrap().push_back(self.file_list[self.selected_table_index.selected().unwrap_or(0)].clone())
                },
                _ => {}
            }
            // Queue list
        } else if self.selected_pane == 1 {
            match key_event.code {
                KeyCode::Char('q') => self.exit(),
                KeyCode::Char('r') => self.load_file_list(),
                KeyCode::Char('d') => if key_event.modifiers.contains(KeyModifiers::CONTROL) { self.selected_queue_index.scroll_down_by(10) },
                KeyCode::Char('u') => if key_event.modifiers.contains(KeyModifiers::CONTROL) { self.selected_queue_index.scroll_up_by(10) },
                KeyCode::Char('j') => self.selected_queue_index.scroll_down_by(1),
                KeyCode::Char('k') => self.selected_queue_index.scroll_up_by(1),
                KeyCode::Tab => self.next_pane(),
                // modify to remvoe item from q
                KeyCode::Enter => {
                    // Popping form the q will need to reset selected value
                    app_state.read().unwrap().queue_list.write().unwrap().push_back(self.file_list[self.selected_table_index.selected().unwrap_or(0)].clone())
                },
                _ => {}
            }
        } else {
            match key_event.code {
                KeyCode::Char('q') => self.exit(),
                KeyCode::Char(' ') => self.toggle_pause(app_state),
                KeyCode::Char('m') => self.toggle_mute(app_state),
                KeyCode::Char('d') => self.volume_down(app_state),
                KeyCode::Char('u') => self.volume_up(app_state),
                KeyCode::Char('l') => self.toggle_looping(app_state),
                KeyCode::Tab => self.next_pane(),
                _ => {}
            }
        }
    }

    fn exit(&mut self) {
        self.exit = true;
    }

    // Maybe worth doing a state machine?
    fn next_pane(&mut self) {
        self.selected_pane += 1;
        if self.selected_pane > 2 {
            self.selected_pane = 0;
        }
    }

    fn toggle_pause(&mut self, app_state: Arc<RwLock<App>>) {
        self.paused = !self.paused;
        let _ = app_state.try_write().map_or(false, |mut s| {
            s.paused = self.paused;
            s.paused
        });
    }

    fn volume_down(&mut self, app_state: Arc<RwLock<App>>) {
        self.volume = cmp::max(self.volume - 10, 10);
        let _ = app_state.try_write().map_or(100, |mut s| {
            s.volume = self.volume;
            s.volume
        });
    }

    fn volume_up(&mut self, app_state: Arc<RwLock<App>>) {
        self.volume = cmp::min(self.volume + 10, 100);
        let _ = app_state.try_write().map_or(100, |mut s| {
            s.volume = self.volume;
            s.volume
        });
    }

    fn toggle_mute(&mut self, app_state: Arc<RwLock<App>>) {
        self.muted = !self.muted;
        let _ = app_state.try_write().map_or(false, |mut s| {
            s.muted = self.muted;
            s.muted
        });
    }

    fn toggle_looping(&mut self, app_state: Arc<RwLock<App>>) {
        self.looping = !self.looping;
        let _ = app_state.try_write().map_or(false, |mut s| {
            s.looping = self.looping;
            s.looping
        });
    }

    fn sort_file_list(&mut self) {
        let compare_title = |a: &MusicMetadata| {
            a.track_title
                .as_ref()
                .unwrap_or(&"".to_string())
                .to_lowercase()
        };

        let compare_artist = |a: &MusicMetadata| {
            a.artist
                .as_ref()
                .unwrap_or(&"".to_string())
                .to_lowercase()
        };

        let compare_album = |a: &MusicMetadata| {
            a.album
                .as_ref()
                .unwrap_or(&"".to_string())
                .to_lowercase()
        };

        match self.src_sorted_state {
            Sorted::Title => {
                self.file_list.sort_by_key(compare_artist);
                self.src_sorted_state = Sorted::Artist;
            },
            Sorted::Artist => {
                self.file_list.sort_by_key(compare_album);
                self.src_sorted_state = Sorted::Album;
            },
            Sorted::Album |
            Sorted::None => {
                self.file_list.sort_by_key(compare_title);
                self.src_sorted_state = Sorted::Title;

            },

        }
    }
}

impl Widget for &App {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let title = Line::from(format!(" {} Music Player ", APPLICATION_NAME).bold());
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

    let mut app = App::default();
    app.load_file_list();

    let shared_app = App::default();
    let app_ref = Arc::new(RwLock::new(shared_app));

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
    let _app_result = app.run(&mut terminal, event_rx, app_ref_clone_tui);

    ratatui::restore();
}
