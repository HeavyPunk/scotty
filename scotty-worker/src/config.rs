use serde::Deserialize;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Config {
    pub workers: WorkersConfig,
    pub amqp_connection_string: String,
    pub redis_connection_string: String,
    pub model: Model,
    pub rag: Rag,
    pub mcp: Mcp,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            workers: WorkersConfig {
                moira: WorkerConfig {
                    pool_size: 1
                }
            },
            rag: Rag {
                embedding_model: "".to_string(),
                connection_string: "".to_string(),
                pool_size: 0,
            },
            model: Model::Ollama(OllamaConfig { model: Default::default(), base_url: Default::default() }),
            amqp_connection_string: Default::default(),
            redis_connection_string: Default::default(),
            mcp: Default::default()
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "type")]
pub enum Model {
    Ollama(OllamaConfig),
    OpenAI(OpenAIConfig),
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct OllamaConfig {
    pub base_url: String,
    pub model: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct OpenAIConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Rag {
    pub embedding_model: String,
    pub connection_string: String,
    pub pool_size: u32,
}

pub type Mcp = Vec<McpConfig>;

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "type")]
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

