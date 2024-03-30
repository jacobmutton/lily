//use symphonia::core::meta::{ColorMode, Visual};

use crate::metadata::metadata::MusicMetadata;

pub fn render_progress_bar(state: &MusicMetadata, width: u16) -> std::string::String {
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

//pub fn get_visuals(visuals: &[Visual], new_visuals: &mut Vec<String>) -> Vec<String> {
//if !visuals.is_empty() {
//for (_idx, visual) in visuals.iter().enumerate() {
//if let Some(usage) = visual.usage {
//new_visuals.push(format!("Usage: {:?}", usage));
//}
//else {
//new_visuals.push(format!("Usage: {:?}", visual.media_type));
//}
//if let Some(dimensions) = visual.dimensions {
//new_visuals.push(format!("Dimensions: {} px x {} px", dimensions.width, dimensions.height));
//}
//if let Some(bpp) = visual.bits_per_pixel {
//new_visuals.push(format!("Bits/Pixel: {}", bpp));
//}
//if let Some(ColorMode::Indexed(colors)) = visual.color_mode {
//new_visuals.push(format!("Pallette: {} colors", colors));
//}
////new_visuals.push(format!("Size: {} bytes", visual.data.len()));
//
//for (_tidx, tag) in visual.tags.iter().enumerate() {
//if let Some(_std_key) = tag.std_key {
//new_visuals.push(tag.value.to_string());
//}
//}
//}
//}
//new_visuals.to_vec()
//}
