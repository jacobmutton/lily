// logging.rs
#![allow(unused_macros, unused_imports, dead_code)]

use std::fs::OpenOptions;
use std::io::Write;
use chrono::Utc;
use crate::APPLICATION_NAME;

pub enum LogSeverity {
    Error,
    Warning,
    Info,
}

impl LogSeverity {
    pub fn as_str(&self) -> &str {
        match self {
            LogSeverity::Error => "ERROR",
            LogSeverity::Warning => "WARNING",
            LogSeverity::Info => "INFO",
        }
    }
}

pub fn log(msg: String, severity: LogSeverity) {
        let now: chrono::DateTime<chrono::Utc> = chrono::Utc::now();
        let timestamp = now.format("%Y-%m-%d %H:%M:%S").to_string();

        let file_path = "log.log";
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file_path)
            .unwrap_or_else(|_| panic!("Unable to open file: {}", file_path));

        // Write the log entry to the file
        writeln!(file, "{} [{}] {} - {}", timestamp, APPLICATION_NAME, severity.as_str(), msg)
            .unwrap_or_else(|_| panic!("Failed to write to log file"));
}

#[macro_export]
macro_rules! error {
    ($msg:expr) => {
        $crate::logging::log($msg, $crate::logging::LogSeverity::Error);
    };
}

#[macro_export]
macro_rules! warning {
    ($msg:expr) => {
        $crate::logging::log($msg, $crate::logging::LogSeverity::Warning);
    };
}

#[macro_export]
macro_rules! info {
    ($msg:expr) => {
        $crate::logging::log($msg, $crate::logging::LogSeverity::Info);
    };
}

