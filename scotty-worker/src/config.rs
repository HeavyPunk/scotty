#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct Config {
    pub workers: WorkersConfig,
    pub amqp_connection_string: &'static str,
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct WorkersConfig {
    pub moira: WorkerConfig
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct WorkerConfig {
    pub pool_size: usize
}

