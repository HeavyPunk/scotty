#[derive(serde::Deserialize)]
pub struct Config {
    pub rabbit: RabbitMq
}

#[derive(serde::Deserialize)]
pub struct RabbitMq {
    pub ampq_connection_string: String
}
