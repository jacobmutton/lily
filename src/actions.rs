pub mod actions {
    use std::{cmp, sync::{Arc, RwLock}};

    use crossterm::event::{KeyCode, KeyEvent};
    use rust_fuzzy_search::fuzzy_compare;
    use serde::Deserialize;

    use crate::{app::{App, Sorted}, info, metadata::metadata::MusicMetadata};

    pub enum InputMode {
        Splash,
        Normal,
        Search
    }

    #[derive(Clone, Debug, Deserialize)]
    pub enum Action {
        // General
        Quit,
        // Audio Controls
        ToggleMute,
        ToggleLoop,
        ToggleAutoPlayback,
        TogglePause,
        VolumeDown,
        VolumeUp,
        SeekForward,
        SeekBackwards,
        NextSong,
        //PrevSong,
        ScrollDown,
        ScrollUp,
        ScrollDownMore,
        ScrollUpMore,
        QueueSong,
        ClearQueue,
        Sort,
        // Search Mode
        StartSearching
    }

    impl Action {
        pub fn handle_action(state: &mut App, key_event: KeyEvent, app_state: Arc<RwLock<App>>) {
            match state.input_mode {
                InputMode::Splash => match key_event.code {
                    _ => state.input_mode = InputMode::Normal
                },
                InputMode::Normal => if let Some(action) = state.config.keymap.0.get(&parse_key_code(key_event)) {
                    match action {
                        Action::Quit => exit(state),
                        Action::ToggleMute => toggle_mute(state, &app_state),
                        Action::ToggleLoop => toggle_looping(state, &app_state),
                        Action::TogglePause => toggle_pause(state, &app_state),
                        Action::ToggleAutoPlayback => toggle_auto_playback(state, &app_state),
                        Action::VolumeDown => volume_down(state, &app_state),
                        Action::VolumeUp => volume_up(state, &app_state),
                        Action::SeekForward => seek_forward(state, &app_state),
                        Action::SeekBackwards => seek_backward(state, &app_state),
                        Action::ScrollDown => scroll_down(state, 1),
                        Action::ScrollUp => scroll_up(state, 1),
                        Action::ScrollDownMore => scroll_down(state, 10),
                        Action::ScrollUpMore => scroll_up(state, 10),
                        Action::QueueSong => queue_song(state, &app_state),
                        Action::ClearQueue => clear_queue(&app_state),
                        Action::Sort => sort_file_list(state),
                        Action::NextSong => next_song(&app_state),
                        Action::StartSearching => {
                            state.input_mode = InputMode::Search;
                            state.input = "".to_string();
                            search(state);
                            state.character_index = 0;
                        }
                    }
                },
                InputMode::Search  => {
                    match key_event.code {
                        KeyCode::Char(to_insert) => {
                            enter_char(state, to_insert);
                            search(state);
                        },
                        KeyCode::Backspace => {
                            delete_char(state);
                            search(state);
                        },
                        KeyCode::Left => move_cursor_left(state),
                        KeyCode::Right => move_cursor_right(state),
                        KeyCode::Esc |
                        KeyCode::Enter |
                        KeyCode::Tab => state.input_mode = InputMode::Normal,
                        _ => {}
                    }
                }
            }
        }
    }

    fn parse_key_code(key_event: KeyEvent) -> String {
        if key_event.modifiers.is_empty() {
            key_event.code.to_string()
        } else {
            format!("<{}-{}>", key_event.modifiers.to_string(), key_event.code.to_string())
        }
    }

    fn exit(state: &mut App) {
        state.exit = true;
    }

    fn toggle_pause(state: &mut App, app_state: &Arc<RwLock<App>>) {
        info!("Pause Toggled".to_string());
        state.paused = !state.paused;
        let _ = app_state.try_write().map_or(false, |mut s| {
            s.paused = state.paused;
            s.paused
        });
    }

    fn toggle_auto_playback(state: &mut App, app_state: &Arc<RwLock<App>>) {
        info!("Auto Playback Toggled".to_string());
        state.auto_playback = !state.auto_playback;
        let _ = app_state.try_write().map_or(false, |mut s| {
            s.auto_playback = state.auto_playback;
            s.auto_playback
        });
    }

    fn volume_down(state: &mut App, app_state: &Arc<RwLock<App>>) {
        info!("Volume Decreased".to_string());
        state.volume = cmp::max(state.volume - 10, 10);
        let _ = app_state.try_write().map_or(100, |mut s| {
            s.volume = state.volume;
            s.volume
        });
    }

    fn volume_up(state: &mut App, app_state: &Arc<RwLock<App>>) {
        info!("Volume Increased".to_string());
        state.volume = cmp::min(state.volume + 10, 100);
        let _ = app_state.try_write().map_or(100, |mut s| {
            s.volume = state.volume;
            s.volume
        });
    }

    fn toggle_mute(state: &mut App, app_state: &Arc<RwLock<App>>) {
        info!("Mute Toggled".to_string());
        state.muted = !state.muted;
        let _ = app_state.try_write().map_or(false, |mut s| {
            s.muted = state.muted;
            s.muted
        });
    }

    fn toggle_looping(state: &mut App, app_state: &Arc<RwLock<App>>) {
        info!("Looping Toggled".to_string());
        state.looping = !state.looping;
        let _ = app_state.try_write().map_or(false, |mut s| {
            s.looping = state.looping;
            s.looping
        });
    }

    fn scroll_down(state: &mut App, amount: u16) {
        state.selected_table_index.scroll_down_by(amount)
    }

    fn scroll_up(state: &mut App, amount: u16) {
        state.selected_table_index.scroll_up_by(amount)
    }

    fn queue_song(state: &mut App, app_state: &Arc<RwLock<App>>) {
        app_state.read().unwrap().queue_list.write().unwrap().push_back(state.filtered_file_list[state.selected_table_index.selected().unwrap_or(0)].clone())
    }

    fn clear_queue(app_state: &Arc<RwLock<App>>) {
        app_state.read().unwrap().queue_list.write().unwrap().clear();
    }

    fn seek_forward(state: &App, app_state: &Arc<RwLock<App>>) {
        if let Ok(mut s) = app_state.try_write() {
            s.seek_to = state.current_song.current_time + 10.0;
        };
    }

    // Little glitchy but works for now
    fn seek_backward(state: &App, app_state: &Arc<RwLock<App>>) {
        if let Ok(mut s) = app_state.try_write() {
            s.seek_to = state.current_song.current_time - 10.0;
        };
    }

    fn next_song(app_state: &Arc<RwLock<App>>) {
        if let Ok(mut state) = app_state.try_write() {
            state.skip_song = true;
        };
    }

    fn sort_file_list(state: &mut App) {
        info!("Sorting Tracks".to_string());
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

        let compare_genre = |a: &MusicMetadata| {
            a.genre
                .as_ref()
                .unwrap_or(&"".to_string())
                .to_lowercase()
        };

        match state.src_sorted_state {
            Sorted::Title => {
                state.filtered_file_list.sort_by_key(compare_artist);
                state.src_sorted_state = Sorted::Artist;
            },
            Sorted::Artist => {
                state.filtered_file_list.sort_by_key(compare_album);
                state.src_sorted_state = Sorted::Album;
            },
            Sorted::Album => {
                state.filtered_file_list.sort_by_key(compare_genre);
                state.src_sorted_state = Sorted::Genre;
            },
            Sorted::Genre |
            Sorted::None => {
                state.filtered_file_list.sort_by_key(compare_title);
                state.src_sorted_state = Sorted::Title;

            },

        }
    }

    fn move_cursor_left(state: &mut App) {
        let cursor_moved_left = state.character_index.saturating_sub(1);
        state.character_index = clamp_cursor(state, cursor_moved_left);
    }

    fn move_cursor_right(state: &mut App) {
        let cursor_moved_right = state.character_index.saturating_add(1);
        state.character_index = clamp_cursor(state, cursor_moved_right);
    }

    fn enter_char(state: &mut App, new_char: char) {
        let index = byte_index(state);
        state.input.insert(index, new_char);
        move_cursor_right(state);
    }

    /// Returns the byte index based on the character position.
    ///
    /// Since each character in a string can be contain multiple bytes, it's necessary to calculate
    /// the byte index based on the index of the character.
    fn byte_index(state: &App) -> usize {
        state.input
            .char_indices()
            .map(|(i, _)| i)
            .nth(state.character_index)
            .unwrap_or(state.input.len())
    }

    fn delete_char(state: &mut App) {
        let is_not_cursor_leftmost = state.character_index != 0;
        if is_not_cursor_leftmost {
            // Method "remove" is not used on the saved text for deleting the selected char.
            // Reason: Using remove on String works on bytes instead of the chars.
            // Using remove would require special care because of char boundaries.

            let current_index = state.character_index;
            let from_left_to_current_index = current_index - 1;

            // Getting all characters before the selected character.
            let before_char_to_delete = state.input.chars().take(from_left_to_current_index);
            // Getting all characters after selected character.
            let after_char_to_delete = state.input.chars().skip(current_index);

            // Put all characters together except the selected one.
            // By leaving the selected one out, it is forgotten and therefore deleted.
            state.input = before_char_to_delete.chain(after_char_to_delete).collect();
            move_cursor_left(state);
        }
    }

    fn clamp_cursor(state: &App, new_cursor_pos: usize) -> usize {
        new_cursor_pos.clamp(0, state.input.chars().count())
    }

    fn search(state: &mut App) {
        state.filtered_file_list = state.file_list.clone().iter().filter(|file| {
            if state.input != ""  {
                return fuzzy_compare(state.input.as_str(), file.display().as_str()) > 0.2;
            }
            true
        }).cloned().collect();
    }

}
