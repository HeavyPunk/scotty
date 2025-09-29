use std::{collections::HashMap, hash::Hash};

use async_trait::async_trait;
use rig::message::Message;
use scotty_lib::storage::{LLMChatStorage, StorageError};

#[derive(Debug)]
pub enum ChatError {
    Storage(String)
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
    async fn get_all_messages(&self) -> Result<Vec<Message>, ChatError>;
    async fn send_message(&mut self, message: String) -> Result<(), ChatError>;
    async fn stop_generation(&mut self) -> Result<(), ChatError>;
    async fn archive_chat(&mut self) -> Result<(), ChatError>;
}

pub struct LLMChatCollection<Key: Eq + Hash> {
    collection: HashMap<Key, Box<dyn LLMChat>>
}

impl<Key> LLMChatCollection<Key> where Key: Eq + Hash {
    pub fn new() -> Self {
        Self { collection: HashMap::new() }
    }

    pub fn add_chat(&mut self, key: Key, chat: Box<dyn LLMChat>) {
        self.collection.insert(key, chat);
    }
    pub fn find_chat(&mut self, key: &Key) -> Option<&mut Box<dyn LLMChat>> {
        self.collection.get_mut(key)
    }
    pub fn remove_chat(&mut self, key: &Key) {
        self.collection.remove(key);
    }
}

pub struct LLMChatWithHistory<Storage, Inner> where Storage: LLMChatStorage, Inner: LLMChat {
    storage: Storage,
    chat_id: String,
    inner: Inner,
}

impl<Storage, Inner> LLMChatWithHistory<Storage, Inner> where Storage: LLMChatStorage + Send + Sync, Inner: LLMChat {
    pub fn new(storage: Storage, chat_id: String, inner: Inner) -> Self {
        Self {
            storage,
            chat_id,
            inner
        }
    }
}

#[async_trait]
impl<Storage, Inner> LLMChat for LLMChatWithHistory<Storage, Inner> where Storage: LLMChatStorage + Send + Sync, Inner: LLMChat {
    async fn get_all_messages(&self) -> Result<Vec<Message>, ChatError> {
        let result = self.storage.get_chat_history().await?;
        Ok(result)
    }
    async fn send_message(&mut self, message: String) -> Result<(), ChatError> {
        self.storage.append_message(&Message::user(message.clone())).await?;
        self.inner.send_message(message).await?;
        Ok(())
    }
    async fn stop_generation(&mut self) -> Result<(), ChatError> {
        self.inner.stop_generation().await?;
        Ok(())
    }
    async fn archive_chat(&mut self) -> Result<(), ChatError> {
        self.inner.archive_chat().await?;
        let messages = self.inner.get_all_messages().await?;
        self.storage.save_chat_history(&messages).await?;
        Ok(())
    }
}


