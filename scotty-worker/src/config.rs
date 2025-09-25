use serde::Deserialize;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Config {
    pub workers: WorkersConfig,
    pub amqp_connection_string: &'static str,
    pub mcp: Mcp,
}

pub type Mcp = Vec<McpConfig>;

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(untagged)]
pub enum McpConfig {
    Remote(RemoteConfig),
    Local(LocalConfig),
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct RemoteConfig {
    #[serde(rename = "type")]
    pub mcp_type: String,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LocalConfig {
    pub command: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct WorkersConfig {
    pub moira: WorkerConfig
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct WorkerConfig {
    pub pool_size: usize
}

