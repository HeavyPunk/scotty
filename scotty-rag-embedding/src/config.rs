use std::{collections::HashMap, path::PathBuf, time::Duration};

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub postgres_connection_string: String,
    pub model: Model,
    pub sources: Vec<Source>,
}

#[derive(Debug, Deserialize)]
pub struct Model {
    pub model: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub enum Source {
    Http(HttpSource),
    Txt(TxtSource),
}

#[derive(Debug, Deserialize)]
pub struct SourceSettings {
    #[serde(with = "humantime_serde")]
    pub indexing_interval: Duration,
}

#[derive(Debug, Deserialize)]
pub struct HttpSource {
    pub settings: SourceSettings,
    pub url: String,
    pub headers: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct TxtSource {
    pub settings: SourceSettings,
    pub file_path: PathBuf
}

