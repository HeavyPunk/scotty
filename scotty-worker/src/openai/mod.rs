use async_trait::async_trait;
use rig::{agent::{self, Agent, PromptRequest}, client::CompletionClient, message::Message, providers::openai::{responses_api::ResponsesCompletionModel, Client, CompletionModel}, vector_store::VectorStoreIndexDyn};
use rmcp::{model::InitializeRequestParam, service::RunningService, RoleClient};

use crate::{chat::{ChatError, LLMChat}, config, ollama::create_mcp_tools};

pub struct OpenaAIChat {
    agent: Agent<ResponsesCompletionModel>,
    _mcp_handlers_local: Vec<RunningService<RoleClient, ()>>,
    _mcp_handlers_remote: Vec<RunningService<RoleClient, InitializeRequestParam>>,
}

impl OpenaAIChat {
    pub async fn start_new(model: &config::OpenAIConfig, mcp: &config::Mcp, vector_store: impl VectorStoreIndexDyn + 'static) -> Self {
        let client = Client::builder(&model.api_key)
            .base_url(&model.base_url)
            .build().unwrap();
        let mcp_tools = create_mcp_tools(mcp).await;
        let mut agent = client.agent(&model.model)
            .dynamic_context(5, vector_store)
            .temperature(0.5)
            .preamble("You - automatic engineer who reacts on alerts from Moira alerting system. You should use tools via MCP(model-context-protocol) to resolve alert reason.");

        for tool in mcp_tools.0 {
            agent = agent.rmcp_tool(tool.0, tool.1);
        }
        let agent = agent.build();

        Self {
            agent: agent,
            _mcp_handlers_local: mcp_tools.1,
            _mcp_handlers_remote: mcp_tools.2,
        }
    }
}

#[async_trait]
impl LLMChat for OpenaAIChat {
    async fn send_message(&mut self, message: Message, mut history: Vec<Message>) -> Result<Message, ChatError> {
        let req = PromptRequest::new(&self.agent, message)
            .with_history(&mut history)
            .multi_turn(100);
        let resp = req.await?;
        return Ok(Message::assistant(resp))
    }

    async fn stop_generation(&mut self) -> Result<(), ChatError> {
        todo!()
    }
}

