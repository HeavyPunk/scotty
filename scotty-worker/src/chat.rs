use std::{collections::HashMap, hash::Hash};

use async_trait::async_trait;
use rig::message::Message;

#[derive(Debug)]
pub enum ChatError {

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

