use std::{path::PathBuf, sync::Arc};

use amiquip::{Connection, Exchange, Publish};
use axum::{routing::{get, post}, Json, Router};
use clap::Parser;
use scotty_lib::{redis::RedisConnectionPool, tasks::CreateMoiraTaskPayload};

use crate::{chat_reading::{get_chat_list, get_chat_messages, get_chat_metadata}, config::Config};

mod config;
mod chat_reading;

#[derive(Debug, clap::Parser)]
struct Args {
    #[arg(short, long)]
    config_path: PathBuf,
}

struct State {
    storage_connection_pool: RedisConnectionPool,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let config = std::fs::read_to_string(&args.config_path)
        .expect("Failed to read config file");
    let config = toml::from_str::<Config>(&config).expect("Failed to deserialize config");
    println!("{:?}", config);

    let state = create_state(&config);
    let shared_state = Arc::new(state);

    let app = Router::new()
        .route("/", get(root))
        .route("/post/v1/moira", post({
            let config = config.clone();
            move |body| create_moira_task(body, config)
        }))
        .route("/api/v1/chats", get({
            let state = shared_state.clone();
            move || get_chat_list(state.storage_connection_pool.clone())
        }))
        .route("/api/v1/chat/messages/{chat_id}", get({
            let state = shared_state.clone();
            move |chat_id| get_chat_messages(state.storage_connection_pool.clone(), chat_id)
        }))
        .route("/api/v1/chat/metadata/{chat_id}", get({
            let state = shared_state.clone();
            move |chat_id| get_chat_metadata(state.storage_connection_pool.clone(), chat_id)
        }));
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

fn create_state(config: &Config) -> State {
    State {
        storage_connection_pool: RedisConnectionPool::new(config.storage.connection_string.clone())
    }
}

async fn root() -> &'static str {
    "Scotty web api service"
}

async fn create_moira_task(Json(payload): Json<CreateMoiraTaskPayload>, config: Config) {
    let rabbit_payload = serde_json::to_vec(&payload).unwrap();
    let mut connection = Connection::insecure_open(&config.rabbit.amqp_connection_string).unwrap();
    let channel = connection.open_channel(None).unwrap();
    let exchange = Exchange::direct(&channel);
    exchange.publish(Publish::new(&rabbit_payload, "moira-alerts")).unwrap();
    connection.close().unwrap();
}

