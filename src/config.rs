pub mod config {
    use serde::Deserialize;
    use std::collections::HashMap;
    use std::fs::File;
    use std::io::Read;
    use std::process::exit;
    use std::env;

    use crate::actions::actions::Action;
    use crate::error;

    #[derive(Clone, Debug, Default, Deserialize)]
    pub struct KeyMap(pub HashMap<String, Action>);

    #[derive(Debug, Deserialize)]
    pub struct AppConfig {
        pub src_dir: String,
    }

    #[derive(Debug, Deserialize)]
    pub struct Config {
        pub application: AppConfig,
        pub keymap: KeyMap,
    }

    impl Config {
        pub fn load_configuration() -> Config {
            let current_dir = env::current_dir().expect("There was an error getting the current dir");
            let mut file = File::open(format!("{}/config.toml", current_dir.display())).expect(format!("Expecting config.toml in root. Looking: {}/config.toml", current_dir.display()).as_str());
            let mut contents = String::new();
            if let Err(error) = file.read_to_string(&mut contents) {
                error!(error.to_string());
                exit(0);
            }

            toml::from_str(&contents).unwrap()
        }
    }
}
