use std::sync::Arc;

use amiquip::{Connection, Exchange, Publish};
use axum::{routing::{get, post}, Json, Router};
use scotty_lib::tasks::CreateMoiraTaskPayload;

use crate::config::Config;

mod config;

#[tokio::main]
async fn main() {
    let shared_state = Arc::new(Config {
        rabbit: config::RabbitMq {
            ampq_connection_string: "amqp://guest:guest@localhost:5672".to_string()
        }
    });

    let app = Router::new()
        .route("/", get(root))
        .route("/moira", post({
            let state = shared_state.clone();
            move |body| create_moira_task(body, state)
        }));
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn root() -> &'static str {
    "Scotty web api service"
}

async fn create_moira_task(Json(payload): Json<CreateMoiraTaskPayload>, state: Arc<Config>) {
    let rabbit_payload = serde_json::to_vec(&payload).unwrap();
    let mut connection = Connection::insecure_open(&state.rabbit.ampq_connection_string).unwrap();
    let channel = connection.open_channel(None).unwrap();
    let exchange = Exchange::direct(&channel);
    exchange.publish(Publish::new(&rabbit_payload, "moira-alerts")).unwrap();
    connection.close().unwrap();
}

