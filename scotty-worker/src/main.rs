use std::sync::Arc;

use amiquip::{Connection, ConsumerMessage, ConsumerOptions, Delivery, QueueDeclareOptions};
use rig_postgres::PostgresVectorStore;
use scotty_lib::{rag::{make_ollama_embedding_model, make_pgvector_pool, make_pgvector_vector_store}, redis::{RedisConnectionPool, RedisLlmChatStorage}, tasks::CreateMoiraTaskPayload};
use chat::LLMChatCollection;
use ollama::OllamaChat;
use tokio::sync::{mpsc::{self, Receiver}, Mutex};

use crate::config::{Config, McpConfig, Rag, WorkerConfig, WorkersConfig};
mod chat;
mod ollama;
mod config;

#[tokio::main]
async fn main() {
    let config = Config {
        workers: WorkersConfig {
            moira: WorkerConfig {
                pool_size: 1
            }
        },
        rag: Rag {
            embedding_model: "mxbai-embed-large".to_string(),
            pool_size: 10,
            connection_string: "postgresql://postgres:example@localhost:5432/mydatabase".to_string(),
        },
        amqp_connection_string: "amqp://guest:guest@localhost:5672",
        redis_connection_string: "redis://127.0.0.1",
        mcp: vec![McpConfig::Local(config::LocalConfig {
            command: "npx".to_string(),
            args: vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-filesystem".to_string(),
                ".".to_string(),
            ]
        }
        )],
    };

    let redis_connection_pool = RedisConnectionPool::new(config.redis_connection_string.to_string());

    let chat_collection = Arc::new(Mutex::new(LLMChatCollection::<String>::new()));

    run_moira_worker(&config, chat_collection.clone(), redis_connection_pool.clone()).await;
    println!("Out");
}

async fn run_moira_worker(config: &Config, chat_collection: Arc<Mutex<LLMChatCollection<String>>>, connection_pool: RedisConnectionPool) {
    let mut connection = Connection::insecure_open(&config.amqp_connection_string).unwrap();
    let channel = connection.open_channel(None).unwrap();
    let queue = channel.queue_declare("moira-alerts", QueueDeclareOptions::default()).unwrap();

    let consumer = queue.consume(ConsumerOptions::default()).unwrap();
    let mut senders = vec![];

    for i in 0..config.workers.moira.pool_size {
        let (tx, rx) = mpsc::channel::<Delivery>(10);
        let chat_collection = chat_collection.clone();
        senders.push(tx);
        println!("Start worker [Moira] {i}");
        let config = config.clone();
        let connection_pool = connection_pool.clone();
        tokio::spawn(async move {
            worker_job(chat_collection, rx, &config, connection_pool).await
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

async fn worker_job(chat_collection: Arc<Mutex<LLMChatCollection<String>>>, mut message: Receiver<Delivery>, config: &Config, connection_pool: RedisConnectionPool) {
    while let Some(delivery) = message.recv().await {
        println!("Fetched message");
        let body = serde_json::from_slice::<CreateMoiraTaskPayload>(&delivery.body).unwrap();
        let mut chat_collection = chat_collection.lock().await;
        observe_alert(&mut chat_collection, &body, config, &connection_pool).await
    }
}

async fn observe_alert(chat_collection: &mut LLMChatCollection<String>, alert: &CreateMoiraTaskPayload, config: &Config, connection_pool: &RedisConnectionPool, ) {
    let chat = match chat_collection.find_chat(&alert.trigger.id) {
        Some(chat) => chat,
        None => {
            let embedding_model = make_ollama_embedding_model(config.rag.embedding_model.clone());
            let embedding_pool = make_pgvector_pool(config.rag.pool_size, &config.rag.connection_string).await;
            let vector_store = make_pgvector_vector_store(embedding_model, embedding_pool);
            let chat = OllamaChat::new(
                "gpt-oss".to_string(),
                (*config.mcp).to_vec(),
                RedisLlmChatStorage::new(alert.trigger.id.clone(), connection_pool.get_pool()),
                vector_store
            );
            chat_collection.add_chat(alert.trigger.id.clone(), Box::new(chat));
            chat_collection.find_chat(&alert.trigger.id).unwrap()
        },
    };
    if alert.events.iter().map(|e| if e.state == "OK" {true} else {false}).reduce(|acc, e| acc & e).unwrap() {
        println!("Stoping LLM");
        chat.stop_generation().await.unwrap();
        chat.archive_chat().await.unwrap();
        chat_collection.remove_chat(&alert.trigger.id);
    } else {
        println!("Try send to LLM {:?}", alert);
        chat.send_message(format!("Look at the serialized Moira alert: ```{:?}``` \n Use MCP tools in context to resolve alert reason.", alert)).await.unwrap();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rig::{client::CompletionClient, completion::ToolDefinition, providers::ollama::{self}};
    use scotty_lib::{redis::RedisConnectionPool, tasks::{CreateMoiraTaskPayload, MoiraEvent, MoiraTrigger}};
    use crate::{chat::LLMChatCollection, config::Config};
    use serde_json::json;

    use crate::observe_alert;

    #[tokio::test]
    async fn test_observe_alert() {
        let mut chat_collection = LLMChatCollection::new();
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

        observe_alert(&mut chat_collection, &alert, &config, &connection_pool).await;
        tokio::time::sleep(Duration::from_secs(10)).await;

        alert.events[0].state = "OK".to_string();
        alert.events[0].old_state = "ERROR".to_string();
        observe_alert(&mut chat_collection, &alert, &config, &connection_pool).await;
        
        let res = chat_collection.find_chat(&"kubernetes-pod".to_string()).unwrap();
        let messages = res.get_all_messages().await.unwrap();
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
