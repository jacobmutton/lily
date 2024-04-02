pub mod ui {
    use std::sync::{Arc, RwLock};

    use ratatui::{buffer::Buffer, layout::{Constraint, Direction, Layout, Position, Rect}, style::{Color, Style, Stylize}, text::{Line, Span, Text}, widgets::{Block, Borders, Padding, Paragraph, Row, Table, Widget}, Frame};

    use crate::{actions::actions::InputMode, app::App, output::render_progress_bar};

    use indoc::indoc;

    pub enum Size {
        Regular,
        Small
    }

    pub struct LilyLogo {
        size: Size
    }


    impl LilyLogo {
        pub const fn new(size: Size) -> Self {
            Self { size }
        }
    }

    impl Widget for LilyLogo {
        fn render(self, area: Rect, buf: &mut Buffer) {
            let logo = self.size.as_str();

            let padded_area = Rect {
                x: area.x,
                y: area.y,
                width: area.width,
                height: area.height,
            };
            Paragraph::new(
                Text::styled(logo, Style::new().fg(Color::Green))
            ).block(
                    Block::new().padding(Padding { left: 0, right: 0, top: (area.height / 2) - 10, bottom: 0 })
                ).centered().render(padded_area, buf);
        }
    }

    impl Size {
        const fn as_str(self) -> &'static str {
            match self {
                Self::Regular => Self::regular(),
                Self::Small => Self::small()
            }
        }

        const fn regular() -> &'static str {
            indoc! {r#"
                _____            _____                    _____        _____
                         /\    \          /\    \                  /\    \      |\    \         
                        /::\____\        /::\    \                /::\____\     |:\____\        
                       /:::/    /        \:::\    \              /:::/    /     |::|   |        
                      /:::/    /          \:::\    \            /:::/    /      |::|   |        
                     /:::/    /            \:::\    \          /:::/    /       |::|   |        
                    /:::/    /              \:::\    \        /:::/    /        |::|   |        
                   /:::/    /               /::::\    \      /:::/    /         |::|   |        
                  /:::/    /       ____    /::::::\    \    /:::/    /          |::|___|______  
                 /:::/    /       /\   \  /:::/\:::\    \  /:::/    /           /::::::::\    \ 
                /:::/____/       /::\   \/:::/  \:::\____\/:::/____/           /::::::::::\____\
                \:::\    \       \:::\  /:::/    \::/    /\:::\    \          /:::/~~~~/~~      
                 \:::\    \       \:::\/:::/    / \/____/  \:::\    \        /:::/    /         
                  \:::\    \       \::::::/    /            \:::\    \      /:::/    /          
                   \:::\    \       \::::/____/              \:::\    \    /:::/    /           
                    \:::\    \       \:::\    \               \:::\    \   \::/    /            
                     \:::\    \       \:::\    \               \:::\    \   \/____/             
                      \:::\    \       \:::\    \               \:::\    \                      
                       \:::\____\       \:::\____\               \:::\____\                     
                        \::/    /        \::/    /                \::/    /                     
                         \/____/          \/____/                  \/____/                      

                By Jacob Mutton
            "#}
        }

        const fn small() -> &'static str {
            indoc! {r#"
                      ___                   ___       ___     
                     /\__\      ___        /\__\     |\__\    
                    /:/  /     /\  \      /:/  /     |:|  |   
                   /:/  /      \:\  \    /:/  /      |:|  |   
                  /:/  /       /::\__\  /:/  /       |:|__|__ 
                 /:/__/     __/:/\/__/ /:/__/        /::::\__\
                 \:\  \    /\/:/  /    \:\  \       /:/~~/~   
                  \:\  \   \::/__/      \:\  \     /:/  /     
                   \:\  \   \:\__\       \:\  \    \/__/      
                    \:\__\   \/__/        \:\__\              
                     \/__/                 \/__/              
                By Jacob Mutton
            "#}
        }
    }

    pub fn render_ui(frame: &mut Frame, state: &mut App, app_state: Arc<RwLock<App>>) {
        // ======================================================================
        // ========================== Calculate Layout ==========================
        // ======================================================================

        let renderable_area = Rect::new(
            frame.area().x + 2,
            frame.area().y + 1,
            frame.area().width - 4,
            frame.area().height - 2
        );

        let outer_layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![
                Constraint::Percentage(65),     // Src Files
                Constraint::Percentage(5),      // Search
                Constraint::Percentage(30),     // Qeueue + Now Playing
            ])
            .split(renderable_area);

        let src_table_area = outer_layout[0];
        let search_area = outer_layout[1];
        let queue_and_now_playing_wrapper = outer_layout[2];

        let queue_and_now_playing_area = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(vec![
                Constraint::Percentage(33),     // Queue
                Constraint::Percentage(67),     // Now Playing
            ])
            .split(queue_and_now_playing_wrapper);

        let queue_area = queue_and_now_playing_area[0];
        let now_playing_wrapper = queue_and_now_playing_area[1];

        let now_playing_area = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![
                Constraint::Percentage(90),     // Metadata + Lyrics
                Constraint::Percentage(10),     // Progress Bar
            ])
            .split(now_playing_wrapper);

        let metadata_area = now_playing_area[0];
        let progress_bar_area = now_playing_area[1];

        let now_playing_metadata_and_lyrics = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(vec![
                Constraint::Percentage(40),     // Metadata
                Constraint::Percentage(60),     // Lyrics
            ])
            .split(metadata_area);

        let metadata_area = now_playing_metadata_and_lyrics[0];
        let _lyrics_area = now_playing_metadata_and_lyrics[1];

        // ======================================================================
        // =========================== Define Colors ============================
        // ======================================================================

        // Make this into some kind ofcolor schema struct
        // Want to be able to parse this
        let (primary_text,
            _secondary_text,
            _table_highlight,
            _background,
            normal_mode_pane,
            search_pane,
            search_pane_text,
        ) = {
            match state.input_mode  {
                InputMode::Splash |
                InputMode::Normal => (
                    Color::White,
                    Color::Indexed(244),
                    Color::Indexed(237),
                    Color::Black,
                    Color::Green,
                    Color::Indexed(244),
                    Color::Indexed(244),
                ),
                InputMode::Search => (
                    Color::White,
                    Color::Indexed(244),
                    Color::Indexed(237),
                    Color::Black,
                    Color::Indexed(244),
                    Color::Green,
                    Color::White,
                )
            }
        };

        // ======================================================================
        // ======================= Define Table Content =========================
        // ======================================================================

        let src_list_content = state.filtered_file_list.iter().enumerate()
            .map(|(i, file)| {
                let (primary, secondary) = {
                    // Shouldn't rely on path to determine what song is currently playing.
                    if state.current_song.path == file.path {
                        (Color::Green, Color::Green)
                    } else {
                        (Color::White, Color::Indexed(244))
                    }
                };
                let (title, author, album, duration, genre) = file.get_data();
                Row::new(vec![
                        Span::styled(i.to_string(), Style::default().fg(secondary)),
                        Span::styled(format!("{}", title), Style::default().fg(primary)),
                        Span::styled(format!("{}", author), Style::default().fg(secondary)),
                        Span::styled(format!("{}", album), Style::default().fg(secondary)),
                        Span::styled(format!("{}", genre), Style::default().fg(secondary)),
                        Span::styled(format!("{}", duration), Style::default().fg(secondary)),
                    ])

            });

        let src_list_widths = [
            Constraint::Percentage(5),
            Constraint::Percentage(30),
            Constraint::Percentage(20),
            Constraint::Percentage(20),
            Constraint::Percentage(20),
        ];

        let src_list_table = Table::new(src_list_content, src_list_widths)
            .column_spacing(1)
            .header(
                Row::new(vec![
                    Span::styled("#", Style::default()),
                    Span::styled("Title", Style::default().fg(primary_text)),
                    Span::styled("Artist", Style::default().fg(primary_text)),
                    Span::styled("Album", Style::default().fg(primary_text)),
                    Span::styled("Genre", Style::default().fg(primary_text)),
                    Span::styled("Duration", Style::default()),
                ])
                    .style(Style::new().bold())
                    .bottom_margin(1),
            )
            .block(
                Block::new()
                    .borders(Borders::ALL).style(Style::default().fg(normal_mode_pane))
                    .title_top(Line::from(format!(" Library <{}> ", state.config.application.src_dir)))
                    .padding(Padding::new(2, 1, 1, 1))
            )
            .row_highlight_style(Style::new().bg(Color::Indexed(237)))
            .highlight_symbol(" > ");


        let queue_list = app_state
            .try_read()
            .map_or_else(
                |_| vec![Row::default()],
                |s| {
                    s.queue_list
                        .try_read()
                        .map_or_else(
                            |_| vec![Row::default()],
                            |q| {
                                q.iter()
                                    .enumerate()
                                    .map(|(i, file)| {
                                        let (title, author, _album, _duration, _genre) = file.get_data();
                                        Row::new(vec![
                                            Span::styled(format!("{}", i), Style::default().fg(Color::White)),
                                            Span::styled(format!("{}", title), Style::default().fg(Color::White)),
                                            Span::styled(format!("{}", author), Style::default().fg(Color::Indexed(244))),
                                        ])
                                    })
                                    .collect()
                            },
                        )
                },
            );

        let queue_list_widths = [
            Constraint::Percentage(5),
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ];

        let queue_table = Table::new(queue_list, queue_list_widths)
            .column_spacing(1)
            .block(
                Block::new()
                    .borders(Borders::ALL).style(Style::default().fg(normal_mode_pane))
                    .title_top(Line::from(" Next Up "))
                    .padding(Padding::new(2, 1, 1, 1))
            )
            .row_highlight_style(Style::new().bg(Color::Indexed(237)))
            .highlight_symbol(" > ");

        // ======================================================================
        // ========================== Render Content ============================
        // ======================================================================

        frame.render_stateful_widget(src_list_table, src_table_area, &mut state.selected_table_index);
        frame.render_stateful_widget(queue_table, queue_area, &mut state.selected_queue_index);

        frame.render_widget(
            Paragraph::new(Span::styled(state.input.to_string(), Style::default().fg(search_pane_text)))
                .block(Block::new()
                    .borders(Borders::ALL)
                    .style(Style::default().fg(search_pane))
                    .padding(Padding::left(2))
                    // Get from controls
                    .title_top(Line::from(" Search </> ".bold()))
                ),
            search_area
        );

        match state.input_mode {
            InputMode::Splash |
            InputMode::Normal => {}
            InputMode::Search => frame.set_cursor_position(Position::new(
                search_area.x + state.character_index as u16 + 3,
                search_area.y + 1,
            )),
        }

        frame.render_widget(
            Paragraph::new("")
                .block(
                    Block::new()
                        .borders(Borders::ALL).style(Style::default().fg(normal_mode_pane))
                        .title_top(Line::from(format!(" Now Playing - Muted: {} | Looping: {} | Auto: {} | Volume: {} ", bool_to_readable(state.muted), bool_to_readable(state.looping), bool_to_readable(state.auto_playback), volume_to_readable(state.volume))))
                ),
            now_playing_wrapper
        );

        frame.render_widget(
            Paragraph::new(state.current_song.display())
                .style(Style::default().fg(primary_text))
                .block(Block::new().padding(Padding::new(3, 1, 2, 1)).style(Style::default().fg(normal_mode_pane))),
            metadata_area
        );

        // Hide lyrics until we can scroll
        //frame.render_widget(
        //Paragraph::new(state.current_song.lyrics.clone().unwrap_or("".to_string()))
        //.style(Style::default().fg(primary_text))
        //.block(Block::new().padding(Padding::new(2, 0, 1, 0)).style(Style::default().fg(normal_mode_pane))),
        //lyrics_area
        //);

        frame.render_widget(
            Paragraph::new(Span::styled(render_progress_bar(&state.current_song, progress_bar_area.width - 4), Style::default().fg(primary_text)))
                .block(
                    Block::default()
                        .padding(Padding::new(2, 0, 0, 0))
                        .style(
                            Style::default()
                                .fg(normal_mode_pane)
                        )
                ),
            progress_bar_area
        );
    }

    fn bool_to_readable(value: bool) -> String {
        if value {
            "On".to_string()
        } else {
            "Off".to_string()
        }
    }

    fn volume_to_readable(value: u8) -> String {
        format!("{}%", value)
    }
}
