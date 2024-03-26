pub use clap::Parser;

#[derive(Parser)]
#[command(name = "Lily Music Player")]
#[command(version = "1.0")]
#[command(about = "Plays audio files.", long_about = None)]
#[command(version, about, long_about = None)]
pub struct Cli {
    #[arg(short, long, default_value_t = 0, help = "Seek to SECONDS in the track.")]
    pub seconds: u16,

    // TODO
    #[arg(short, long, default_value_t = 0, help = "Play TRACK.")]
    pub track: u8,

    #[arg(short, long, default_value_t = false, help = "Get media information without playback or decoding.")]
    pub probe_only: bool,

    #[arg(short, long, default_value_t = false, help = "Decode and verify that decoded media is valid but don't play.")]
    pub verify_only: bool,

    // TODO
    #[arg(long, default_value_t = false, help = "Decode only (benchmarking).")]
    pub decode_only: bool,

    #[arg(long, default_value_t = false, help = "Run yt-dlp.")]
    pub download: bool,

    #[arg(short, long, default_value_t = false, help = "Get a chromeprint of some audio.")]
    pub fingerprint: bool,

    #[arg(long, default_value_t = false, help = "Start server mode.")]
    pub server: bool,

    #[arg(long, default_value_t = false, help = "Start client mode.")]
    pub client: bool,

    #[arg(short, long, default_value_t = false, help = "Start client mode.")]
    pub app_mode: bool,

    // Path of audiofile
    pub path: std::path::PathBuf
}

