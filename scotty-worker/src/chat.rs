use async_trait::async_trait;
use rig::{completion::PromptError, message::Message};
use scotty_lib::storage::StorageError;

#[derive(Debug)]
pub enum ChatError {
    Storage(String),
    PromptError(PromptError),
    InvalidStateTransition,
}

impl From<PromptError> for ChatError {
    fn from(value: PromptError) -> Self {
        Self::PromptError(value)
    }
}

impl From<StorageError> for ChatError {
    fn from(value: StorageError) -> Self {
        match value {
            StorageError::RedisError(redis_error) => ChatError::Storage(redis_error.to_string()),
            StorageError::Serde(e) => ChatError::Storage(e),
            StorageError::InvalidRole => ChatError::Storage("InvalidRole".to_string()),
            StorageError::R2D2Error(e) => ChatError::Storage(e),
        }
    }
}

#[async_trait]
pub trait LLMChat: Send + Sync {
    async fn send_message(&mut self, message: Message, history: Vec<Message>) -> Result<Message, ChatError>;
    async fn stop_generation(&mut self) -> Result<(), ChatError>;
}

