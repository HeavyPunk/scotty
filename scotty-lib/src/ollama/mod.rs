use std::{sync::{Arc, Mutex}, time::Duration};

use async_trait::async_trait;
use rig::{client::CompletionClient, completion::{Chat, Prompt, ToolDefinition}, message::Message, providers::ollama::Client, tool::Tool};
use serde_json::json;
use tokio::{sync::mpsc::{self, Sender}, task::JoinHandle};

use crate::chat::{LLMChat};

pub struct OllamaChat {
    messages_log: Arc<Mutex<Vec<Message>>>,
    sender: Sender<String>,
    chat_task: JoinHandle<()>,
    stop_token: Arc<Mutex<bool>>,
}

impl OllamaChat {
    pub fn new(model: String) -> Self {
        let (tx, mut rx) = mpsc::channel::<String>(100);
        let message_log = Arc::new(Mutex::new(vec![]));
        let corutine_message_log = message_log.clone();
        let stop_token = Arc::new(Mutex::new(false));
        let corutine_stop_token = stop_token.clone();
        let task = tokio::spawn(async move {
            let ollama = Client::new();
            let agent = ollama.agent(&model)
                .preamble("You - automatic engineer who reacts on alerts from Moira alerting system. You should use tools via MCP(model-context-protocol) to resolve alert reason.")
                .tool(KuberTestTool)
                .build();
            while (!*corutine_stop_token.lock().unwrap()) && let Some(msg) = rx.recv().await {           
                corutine_message_log.lock().unwrap().push(Message::user(&msg));
                let cloned = corutine_message_log.lock().unwrap().clone();
                let resp = agent.chat(msg, cloned).await.unwrap();
                corutine_message_log.lock().unwrap().push(Message::assistant(resp));
            }
        });

        Self {
            messages_log: message_log,
            stop_token: stop_token,
            sender: tx,
            chat_task: task,
        }
    }
}

#[async_trait]
impl LLMChat for OllamaChat {
    async fn get_all_messages(&self) -> Result<Vec<Message>, crate::chat::ChatError> {
        let lock = self.messages_log.lock().unwrap();
        return Ok(lock.to_vec());
    }

    async fn send_message(&mut self, message: String) -> Result<(), crate::chat::ChatError> {
        self.sender.send(message).await.unwrap();
        return Ok(());
    }

    async fn stop_generation(&mut self) -> Result<(), crate::chat::ChatError> {
        *self.stop_token.lock().unwrap() = true;
        while !self.chat_task.is_finished() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        return Ok(());
    }

    async fn archive_chat(&mut self) -> Result<(), crate::chat::ChatError> {
        Ok(())
    }
}

struct KuberTestTool;

#[derive(Debug)]
enum KuberError {

}

impl std::fmt::Display for KuberError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            _ => write!(f, "Nothing")

        }
    }
}

impl core::error::Error for KuberError {
    
}

#[derive(Debug, serde::Deserialize)]
struct KuberArgs {
    namespace: String,
    deployment: String,
}

impl Tool for KuberTestTool {
    const NAME: &'static str = "restart_kuber_deployment";

    type Error = KuberError;

    type Args = KuberArgs;

    type Output = bool;

    async fn definition(&self, _prompt: String) -> ToolDefinition {
        ToolDefinition {
            name: "restart_kuber_deployment".to_string(),
            description: "Restarts kubernetes deployment in the namespace".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "namespace": {"type": "string", "description": "Kubernetes namespace"},
                    "deployment": {"type": "string", "description": "Deployment which should be restartered"}
                },
                "required": ["namespace", "deployment"]
            })
        }
    }

    async fn call(
        &self,
        args: Self::Args,
    ) -> Result<Self::Output, Self::Error> {
        println!("Invoked: {:?}", args);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::{chat::LLMChat, ollama::OllamaChat};


    #[tokio::test]
    async fn test() {
        let mut chat = OllamaChat::new("gpt-oss".to_string());
        let _ = chat.send_message("Restart deployment autoworker-api in the autoworker namespace".to_string()).await;
        tokio::time::sleep(Duration::from_secs(10)).await;
        let _ = chat.stop_generation().await;
        let messages = chat.get_all_messages().await.unwrap();
        println!("{:?}", messages)
    }
}

