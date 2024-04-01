pub mod metadata {
    use std::path::PathBuf;

    use image::DynamicImage;

    #[derive(PartialEq, Clone, Debug, Default)]
    pub struct MusicMetadata {
        pub track_title: Option<String>,
        pub artist: Option<String>,
        pub genre: Option<String>,
        pub track_number: Option<String>,
        pub album: Option<String>,
        pub disc_number: Option<String>,
        pub date: Option<String>,
        pub lyrics: Option<String>,
        pub path: PathBuf,
        pub duration: f64,
        pub current_time: f64,
        pub image: Option<DynamicImage>,
        pub image_path: Option<PathBuf>,
    }

    impl MusicMetadata {
        pub fn get_data(&self) -> (String, String, String, String, String) {
            let track_title = self.track_title.as_ref().unwrap_or(&"N/A".to_string()).to_string();
            let artist = self.artist.as_ref().unwrap_or(&"N/A".to_string()).to_string();
            let album = self.album.as_ref().unwrap_or(&"N/A".to_string()).to_string();
            let duration = self.duration.to_string();
            let genre = self.genre.as_ref().unwrap_or(&"N/A".to_string()).to_string();
            (track_title, artist, album, duration, genre)  // Return as tuple
        }

        pub fn display(&self) -> String {
            format!(
                "Title: \t\t{}\n\
                    Artist: \t\t{}\n\
                    Genre: \t\t{}\n\
                    Track: \t\t{}\n\
                    Album: \t\t{}\n\
                    Disc No: \t\t{}\n\
                    Release: \t\t{}",
                self.track_title.as_ref().unwrap_or(&"N/A".to_string()),
                self.artist.as_ref().unwrap_or(&"N/A".to_string()),
                self.genre.as_ref().unwrap_or(&"N/A".to_string()),
                self.track_number.as_ref().unwrap_or(&"N/A".to_string()),
                self.album.as_ref().unwrap_or(&"N/A".to_string()),
                self.disc_number.as_ref().unwrap_or(&"N/A".to_string()),
                self.date.as_ref().unwrap_or(&"N/A".to_string())
            )
        }
    }
}
