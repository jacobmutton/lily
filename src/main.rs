/* TODO
*
* Poping from queue too fast causes a crash
* Add padding to all blocks
* Add padding to application
* Add shuffle and auto play
* Fix seeking
* Reduce cpu usage.. Likely wasted cycels polling
*
* Add client-server functionality
*   Add a setting to enable/disable songs be downloaded remotely
*   Add whitelist of ip for incoming outgoing
*   Add a (download on listen) setting
*   Add table column to show songs that are currently being downloaded from an external source
*   Add a modified table view to browse remote songs
* Add different colors for now playing information
* Reducee cloning (lifetimes... ugh)
*
* Add the ability to change output devices (sinks). Popup or settings page at this pt?
* Prevent crashing on unknown keybinds, should kjuitly log errs
* Add settings modal or tab?, Settings should show configurations set in file
* Add a modal or tab log viewer
*
* Folder support?
*
*
*/

mod cli;
mod output;
mod simple;
mod playback;
mod logging;
mod app;

mod config;
mod actions;
mod metadata;
mod ui;

use std::sync::{mpsc, Arc, RwLock};
use std::thread;

use app::App;

const APPLICATION_NAME: &str = "Lily";

fn main() {
    info!("Application Starting".to_string());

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
    info!("Application Stopping".to_string());
}
