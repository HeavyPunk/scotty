use std::path::PathBuf;

use amiquip::{Connection, ConsumerMessage, ConsumerOptions, Delivery, QueueDeclareOptions};
use clap::Parser;
use rig::message::Message;
use scotty_lib::{rag::{make_ollama_embedding_model, make_pgvector_pool, make_pgvector_vector_store}, redis::{RedisConnectionPool, RedisLlmChatStorage}, storage::LLMChatStorage, tasks::CreateMoiraTaskPayload};
use tokio::sync::mpsc::{self, Receiver};

use crate::{chat::LLMChat, config::Config, ollama::stateless::OllamaChat, openai::OpenaAIChat, stateless_chat::StatelessChat};
mod chat;
mod stateless_chat;
mod ollama;
mod openai;

mod config;

#[derive(clap::Parser, Debug)]
struct Args {
    #[arg(short, long)]
    config_path: PathBuf,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let config = std::fs::read_to_string(&args.config_path)
        .expect("Failed to read config file");
    let config = toml::from_str::<Config>(&config).expect("Failed to deserialize config");
    println!("{:?}", config);

    let redis_connection_pool = RedisConnectionPool::new(config.redis_connection_string.to_string());

    run_moira_worker(&config, redis_connection_pool.clone()).await;
    println!("Out");
}

async fn run_moira_worker(config: &Config, connection_pool: RedisConnectionPool) {
    let mut connection = Connection::insecure_open(&config.amqp_connection_string).unwrap();
    let channel = connection.open_channel(None).unwrap();
    let queue = channel.queue_declare("moira-alerts", QueueDeclareOptions::default()).unwrap();

    let consumer = queue.consume(ConsumerOptions::default()).unwrap();
    let mut senders = vec![];

    for i in 0..config.workers.moira.pool_size {
        let (tx, rx) = mpsc::channel::<Delivery>(10);
        senders.push(tx);
        println!("Start worker [Moira] {i}");
        let config = config.clone();
        let connection_pool = connection_pool.clone();
        tokio::spawn(async move {
            worker_job(rx, &config, connection_pool).await
        });
    }

    let mut index = 0;
    for (_, message) in consumer.receiver().iter().enumerate() {
        match message {
            ConsumerMessage::Delivery(delivery) => {
                consumer.ack(delivery.clone()).unwrap();
                index = index % senders.len();
                senders[index].send(delivery).await.unwrap();
                index += 1;
            },
            _ => {}
        };
    }
}

async fn worker_job(mut message: Receiver<Delivery>, config: &Config, connection_pool: RedisConnectionPool) {
    while let Some(delivery) = message.recv().await {
        println!("Fetched message");
        let body = serde_json::from_slice::<CreateMoiraTaskPayload>(&delivery.body).unwrap();
        observe_alert(&body, config, &connection_pool).await
    }
}

async fn observe_alert(alert: &CreateMoiraTaskPayload, config: &Config, connection_pool: &RedisConnectionPool, ) {
    let embedding_model = make_ollama_embedding_model(config.rag.embedding_model.clone());
    let embedding_pool = make_pgvector_pool(config.rag.pool_size, &config.rag.connection_string).await;
    let vector_store = make_pgvector_vector_store(embedding_model, embedding_pool);

    match &config.model {
        config::Model::Ollama(ollama_config) => {
            let chat = OllamaChat::start_new(&ollama_config, &config.mcp, vector_store).await;
            let chat = StatelessChat::new(chat, RedisLlmChatStorage::new(alert.trigger.id.clone(), connection_pool.get_pool()));
            make_magic(chat, alert).await;
        },
        config::Model::OpenAI(open_aiconfig) => {
            let chat = OpenaAIChat::start_new(&open_aiconfig, &config.mcp, vector_store).await;
            let chat = StatelessChat::new(chat, RedisLlmChatStorage::new(alert.trigger.id.clone(), connection_pool.get_pool()));
            make_magic(chat, alert).await;
        },
    };

}

async fn make_magic(mut chat: StatelessChat<impl LLMChat, impl LLMChatStorage>, alert: &CreateMoiraTaskPayload) {
    if alert.events.iter().map(|e| if e.state == "OK" {true} else {false}).reduce(|acc, e| acc & e).unwrap() {
        println!("Stoping LLM");
        chat.stop_generation().await.unwrap();
        chat.archive_chat().await.unwrap();
    } else {
        println!("Try send to LLM {:?}", alert);
        chat.send_message(Message::user(format!("Look at the serialized alert: ```{:?}``` \n Use MCP tools in context to resolve alert reason.", alert))).await.unwrap();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rig::{client::CompletionClient, completion::ToolDefinition, providers::ollama::{self}};
    use scotty_lib::{redis::{RedisConnectionPool, RedisLlmChatStorage}, storage::LLMChatStorage, tasks::{CreateMoiraTaskPayload, MoiraEvent, MoiraTrigger}};
    use crate::config::Config;
    use serde_json::json;

    use crate::observe_alert;

    #[tokio::test]
    async fn test_observe_alert() {
        let mut alert = CreateMoiraTaskPayload {
            trigger: MoiraTrigger {
                id: "kubernetes-pod".to_string(),
                name: "kubernetes pod requested a CPU limit".to_string(),
                description: "Alert triggers when a pod requested a more CPU than limited. Check for graphics and metrics or just restart related deployment.".to_string(),
                tags: vec!["triggerTag1".to_string(), "triggerTag2".to_string()]
            },
            events: vec![MoiraEvent {
                metric: "namespace=autoworker;deployment=autoworker-api;pod=autoworker-api-f1331ac-1ca14".to_string(),
                value: 8,
                timestamp: 499165200,
                trigger_event: false,
                state: "ERROR".to_string(),
                old_state: "OK".to_string(),
            }]
        };
        let config = Config::default();
        let connection_pool = RedisConnectionPool::new("redis://127.0.0.1/".to_string());

        observe_alert(&alert, &config, &connection_pool).await;
        tokio::time::sleep(Duration::from_secs(10)).await;

        alert.events[0].state = "OK".to_string();
        alert.events[0].old_state = "ERROR".to_string();
        observe_alert(&alert, &config, &connection_pool).await;

        let storage = RedisLlmChatStorage::new("kubernetes-pod".to_string(), connection_pool.get_pool());
        let messages = storage.get_chat_history().await.unwrap();
        
        println!("{:?}", messages)
    }

    #[tokio::test]
    async fn test() {
        let ollama = ollama::Client::new();
        let completion_model = ollama.completion_model("mistral");
        let resp = rig::completion::CompletionRequestBuilder::new(completion_model, "What is the weather in Berlin?")
            .preamble("You can use tools via MCP(model-context-protocol).".to_string())
            .tool(ToolDefinition {
                name: "get_weather".to_string(),
                description: "Fetches current weather by location".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "location": {"type": "string", "description": "City name"}
                    },
                    "required": ["location"]
                })
            })
            .temperature(0.5)
            .send()
            .await;
        println!("{:?}", resp)
    }
}
