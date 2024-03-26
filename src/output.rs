use std::env;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::str::FromStr;

use symphonia::core::meta::{ColorMode, Tag, Visual};

use crate::playback;
use crate::Config;
use crate::Song;

pub fn get_formatted_song_metadata(state: &Song) -> std::string::String {
    let current_dir = env::current_dir().unwrap();
    let mut file = File::open(format!("{}/config.toml", current_dir.display())).expect(format!("Expecting config.toml in root. Looking: {}/config.toml", current_dir.display()).as_str());
    let mut contents = String::new();

    file.read_to_string(&mut contents).unwrap();

    let config: Config = toml::from_str(&contents).unwrap();

    let mut output = "".to_string();
    if state.path != PathBuf::from_str("").unwrap() {
        let tags = playback::get_tags(
            &PathBuf::from_str(
                format!("{}/{}/{}",
                    current_dir.display(),
                    config.application.src_dir,
                    state.path.to_str().unwrap()
                ).as_str()
            ).unwrap()
        );
        for tag in tags.iter() {
            output.push_str(tag);
            output.push_str("\n");
        }
    }
    output
}

pub fn render_progress_bar(state: &Song, width: u16) -> std::string::String {
    let current_track_duration: f64 = state.current_time;
    let track_duration: f64 = state.duration;

    let track_duration_seconds = track_duration % 60.0;
    let track_duration_minutes = (track_duration / 60.0) % 60.0;
    let track_duration_hours = (track_duration / 60.0) / 60.0;

    let current_track_duration_seconds = current_track_duration % 60.0;
    let current_track_duration_minutes = (current_track_duration / 60.0) % 60.0;
    let current_track_duration_hours = (current_track_duration / 60.0) / 60.0;

    let completion_percent = (current_track_duration as f32) / (track_duration as f32);

    let loading_bar_length = (width - 30) as f32;

    let loaded = completion_percent * loading_bar_length;
    let unloaded = loading_bar_length - loaded;

    let mut progress_bar = String::new();

    for _ in 0..(loaded as u32) {
        progress_bar += "#";
    }
    for _ in 0..(unloaded as u32) {
        progress_bar += "-";
    }

    format!(
        "Now Playing: {}:{:0>2}:{:0>2.1} [{}] {}:{:0>2}:{:0>2.1}",
        current_track_duration_hours as u32,
        current_track_duration_minutes as u32,
        current_track_duration_seconds as u32,
        progress_bar,
        track_duration_hours as u32,
        track_duration_minutes as u32,
        track_duration_seconds as u32
    )
}

pub fn get_tags(tags: &[Tag], new_tags: &mut Vec<String>) ->  Vec<String> {
    if !tags.is_empty() {
        for tag in tags.iter().filter(|tag| tag.is_known()) {
            new_tags.push(tag.value.to_string());
        }

        for tag in tags.iter().filter(|tag| !tag.is_known()) {
            new_tags.push(tag.value.to_string());
        }
    }
    new_tags.to_vec()
}

pub fn get_visuals(visuals: &[Visual], new_visuals: &mut Vec<String>) -> Vec<String> {
    if !visuals.is_empty() {
        for (_idx, visual) in visuals.iter().enumerate() {
            if let Some(usage) = visual.usage {
                new_visuals.push(format!("Usage: {:?}", usage));
            }
            else {
                new_visuals.push(format!("Usage: {:?}", visual.media_type));
            }
            if let Some(dimensions) = visual.dimensions {
                new_visuals.push(format!("Dimensions: {} px x {} px", dimensions.width, dimensions.height));
            }
            if let Some(bpp) = visual.bits_per_pixel {
                new_visuals.push(format!("Bits/Pixel: {}", bpp));
            }
            if let Some(ColorMode::Indexed(colors)) = visual.color_mode {
                new_visuals.push(format!("Pallette: {} colors", colors));
            }
            new_visuals.push(format!("Size: {} bytes", visual.data.len()));

            for (_tidx, tag) in visual.tags.iter().enumerate() {
                if let Some(_std_key) = tag.std_key {
                    new_visuals.push(tag.value.to_string());
                }
            }
        }
    }
    new_visuals.to_vec()
}
