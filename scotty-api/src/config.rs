#[derive(Debug, Clone, serde::Deserialize)]
pub struct Config {
    pub rabbit: RabbitMq,
    pub storage: Storage,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct RabbitMq {
    pub amqp_connection_string: String
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Storage {
    pub connection_string: String,
}
