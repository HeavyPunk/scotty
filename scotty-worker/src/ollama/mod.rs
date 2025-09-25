use std::{sync::{Arc, Mutex}, time::Duration, usize};

use async_trait::async_trait;
use rig::{agent::{PromptRequest, StreamingPromptRequest}, client::{AsCompletion, CompletionClient}, completion::{Chat, Prompt}, message::Message, providers::ollama::Client};
use rmcp::{model::InitializeRequestParam, service::RunningService, transport::{SseClientTransport, TokioChildProcess}, RoleClient, ServiceExt as _};
use tokio::{process::Command, sync::mpsc::{self, Sender}, task::JoinHandle};

use crate::{chat::LLMChat, config::{self, McpConfig}};

pub struct OllamaChat {
    messages_log: Arc<Mutex<Vec<Message>>>,
    sender: Sender<String>,
    chat_task: JoinHandle<()>,
    stop_token: Arc<Mutex<bool>>,
}

impl OllamaChat {
    pub fn new(model: String, mcp: config::Mcp) -> Self {
        let (tx, mut rx) = mpsc::channel::<String>(100);
        let message_log = Arc::new(Mutex::new(vec![]));
        let corutine_message_log = message_log.clone();
        let stop_token = Arc::new(Mutex::new(false));
        let corutine_stop_token = stop_token.clone();
        let task = tokio::spawn(async move {
            let ollama = Client::new();
            let mcp_tools = create_mcp_tools(&mcp).await;
            let mut agent = ollama.agent(&model)
                .temperature(0.5)
                .preamble("You - automatic engineer who reacts on alerts from Moira alerting system. You should use tools via MCP(model-context-protocol) to resolve alert reason.");
            for tool in mcp_tools.0 {
                agent = agent.rmcp_tool(tool.0, tool.1);
            }
            let agent = agent.build();
            while (!*corutine_stop_token.lock().unwrap()) && let Some(msg) = rx.recv().await {           
                corutine_message_log.lock().unwrap().push(Message::user(&msg));
                let mut cloned = corutine_message_log.lock().unwrap().clone();

                let req = PromptRequest::new(&agent, msg)
                    .with_history(&mut cloned)
                    .multi_turn(100);
                let resp = req.await.unwrap();
                println!("{resp}");
                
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

async fn create_mcp_tools(config: &config::Mcp) -> (Vec<(rmcp::model::Tool, rmcp::service::ServerSink)>, Vec<RunningService<RoleClient, ()>>, Vec<RunningService<RoleClient, InitializeRequestParam>>) {
    let mut tools: Vec<(rmcp::model::Tool, rmcp::service::ServerSink)> = vec![];
    let mut local_handlers = vec![];
    let mut remote_handlers = vec![];
    for config_tool in config {
        match config_tool {
            McpConfig::Remote(remote_config) => {
                let transport = SseClientTransport::start(remote_config.url.clone()).await.unwrap();
                let client_info = rmcp::model::ClientInfo {
                    protocol_version: Default::default(),
                    capabilities: Default::default(),
                    client_info: rmcp::model::Implementation {
                        name: "scotty-client".to_string(),
                        version: "0.1".to_string(),
                    }
                };
                let service = client_info.serve(transport).await.unwrap();
                for tool in service.list_all_tools().await.unwrap() {
                    tools.push((tool, service.clone()));
                }
                remote_handlers.push(service);
            },
            McpConfig::Local(local_config) => {
                let mut cmd = Command::new(local_config.command.clone());
                cmd.args(local_config.args.clone());
                let child = TokioChildProcess::new(cmd).unwrap();
                let service = ().serve(child).await.unwrap();
                for tool in service.list_all_tools().await.unwrap() {
                    tools.push((tool, service.clone()));
                }
                local_handlers.push(service);
            },
        };
    }
    return (tools, local_handlers, remote_handlers);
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::{chat::LLMChat, config::{self, McpConfig}, ollama::OllamaChat};


    #[tokio::test]
    async fn test() {
        let mcp = vec![
            McpConfig::Local(config::LocalConfig {
                command: "npx".to_string(),
                args: vec![
                    "-y".to_string(),
                    "@modelcontextprotocol/server-filesystem".to_string(),
                    ".".to_string(),
                ]
            })
        ];
        let mut chat = OllamaChat::new("gpt-oss".to_string(), mcp);
        let _ = chat.send_message("List all files in current directory not recourcive".to_string()).await;
        tokio::time::sleep(Duration::from_secs(10)).await;
        let _ = chat.stop_generation().await;
        let messages = chat.get_all_messages().await.unwrap();
        println!("{:?}", messages)
    }
}

