//! Configuration loading: optional TOML file, then CLI/env overrides.

use std::path::{Path, PathBuf};

use serde::Deserialize;

const DEFAULT_BIND: &str = "127.0.0.1:8080";
const DEFAULT_LOG_FILTER: &str = "info";
const DEFAULT_WORKER_THREADS: usize = 1;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    bind: Option<String>,
    data_dir: Option<PathBuf>,
    log_filter: Option<String>,
    worker_threads: Option<usize>,
}

/// Resolved runtime configuration.
#[derive(Debug, Clone)]
pub struct Config {
    pub bind: String,
    pub data_dir: PathBuf,
    pub log_filter: String,
    pub worker_threads: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file: {0}")]
    Read(#[from] std::io::Error),
    #[error("failed to parse config file: {0}")]
    Parse(#[from] toml::de::Error),
}

impl Config {
    /// Resolves configuration with this precedence:
    /// CLI/env values > TOML file > built-in defaults.
    pub fn resolve(
        path: Option<&Path>,
        bind: Option<String>,
        data_dir: Option<PathBuf>,
        log_filter: Option<String>,
        worker_threads: Option<usize>,
    ) -> Result<Self, ConfigError> {
        let file = match path {
            Some(path) => {
                let text = std::fs::read_to_string(path)?;
                toml::from_str(&text)?
            }
            None => FileConfig::default(),
        };

        Ok(Self {
            bind: bind
                .or(file.bind)
                .unwrap_or_else(|| DEFAULT_BIND.to_owned()),
            data_dir: data_dir
                .or(file.data_dir)
                .unwrap_or_else(|| PathBuf::from("./data")),
            log_filter: log_filter
                .or(file.log_filter)
                .unwrap_or_else(|| DEFAULT_LOG_FILTER.to_owned()),
            worker_threads: worker_threads
                .or(file.worker_threads)
                .unwrap_or(DEFAULT_WORKER_THREADS)
                .max(1),
        })
    }
}
