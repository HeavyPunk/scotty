use std::time::Duration;

use rig::message::Message;
use scotty_lib::storage::{ChatState, LLMChatStorage};

use crate::chat::{ChatError, LLMChat};

pub struct StatelessChat<Chat, Storage>
    where
        Chat: LLMChat,
        Storage: LLMChatStorage
{
    chat: Chat,
    storage: Storage,
}

impl<Chat, Storage> StatelessChat<Chat, Storage>
    where Chat: LLMChat,
        Storage: LLMChatStorage,
{
    pub fn new(chat: Chat, storage: Storage) -> Self {
        Self { chat, storage }
    }

    pub async fn send_message(&mut self, message: Message) -> Result<(), ChatError> {
        loop {
            let chat_metadata = self.storage.get_chat_metadata().await?;
            match chat_metadata.chat_state {
                ChatState::Ready | ChatState::Stopped => {
                    let mut metadata = chat_metadata.clone();
                    metadata.chat_state = ChatState::Working;
                    self.storage.update_chat_metadata(&metadata).await?;
                    break;
                },
                ChatState::Working => {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                },
                ChatState::Archived => {
                    return Err(ChatError::InvalidStateTransition)
                },
            }
        }
        let history = self.storage.get_chat_history().await?;
        self.storage.append_message(&message).await?;
        let answer = self.chat.send_message(message, history).await?;
        self.storage.append_message(&answer).await?;

        let mut chat_metadata = self.storage.get_chat_metadata().await?;
        chat_metadata.chat_state = ChatState::Ready;
        self.storage.update_chat_metadata(&chat_metadata).await?;
        Ok(())
    }

    pub async fn stop_generation(&mut self) -> Result<(), ChatError> {
        loop {
            let chat_metadata = self.storage.get_chat_metadata().await?;
            match chat_metadata.chat_state {
                ChatState::Ready | ChatState::Stopped | ChatState::Working => {
                    let mut metadata = chat_metadata.clone();
                    metadata.chat_state = ChatState::Stopped;
                    self.storage.update_chat_metadata(&metadata).await?;
                    break;
                },
                ChatState::Archived => {
                    return Err(ChatError::InvalidStateTransition)
                },
            }
        }
        Ok(())
    }

    pub async fn archive_chat(&mut self) -> Result<(), ChatError> {
        loop {
            let chat_metadata = self.storage.get_chat_metadata().await?;
            match chat_metadata.chat_state {
                ChatState::Ready | ChatState::Stopped => {
                    let mut metadata = chat_metadata.clone();
                    metadata.chat_state = ChatState::Archived;
                    self.storage.update_chat_metadata(&metadata).await?;
                    break;
                },
                ChatState::Working | ChatState::Archived => {
                    return Err(ChatError::InvalidStateTransition);
                },
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use rig::message::Message;
    use scotty_lib::storage::{ChatMetadata, ChatState, LLMChatStorage, StorageError};

    use crate::{chat::{ChatError, LLMChat}, stateless_chat::StatelessChat};

    struct FakeStorage<'a> {
        metadata_log: &'a mut Vec<ChatMetadata>,
        chat_log: &'a mut Vec<Message>,
    }

    #[async_trait]
    impl<'a> LLMChatStorage for FakeStorage<'a> {
        async fn save_chat_history(&mut self, messages: &Vec<Message>) -> Result<(), StorageError> {
            *self.chat_log = messages.clone();
            Ok(())
        }

        async fn append_message(&mut self, message: &Message) -> Result<(), StorageError> {
            self.chat_log.push(message.clone());
            Ok(())
        }

        async fn get_chat_history(&self) -> Result<Vec<Message>, StorageError> {
            Ok(self.chat_log.clone())
        }

        async fn get_chat_metadata(&self) -> Result<ChatMetadata, StorageError> {
            Ok(self.metadata_log.last().unwrap_or(&ChatMetadata{chat_state: ChatState::Ready}).clone())
        }

        async fn update_chat_metadata(&mut self, metadata: &ChatMetadata) -> Result<(), StorageError> {
            self.metadata_log.push(metadata.clone());
            Ok(())
        }

        async fn get_all_chats(&self) ->  Result<Vec<String>, StorageError> {
            Ok(vec![])
        }

        async fn clear(&mut self) -> Result<(), StorageError> {
            Ok(())
        }
    }

    struct FakeChat;

    #[async_trait]
    impl LLMChat for FakeChat {
        async fn send_message(&mut self, _message: Message, _history: Vec<Message>) -> Result<Message, ChatError> {
            Ok(Message::assistant("fake message"))
        }

        async fn stop_generation(&mut self) -> Result<(), ChatError> {
            Ok(())
        }

    }

    #[tokio::test]
    async fn should_be_ok_on_single_thread() {
        let (mut metadata_log, mut chat_log) = (vec![], vec![]);
        {
            let (fake_chat, fake_storage) = (FakeChat{}, FakeStorage{metadata_log: &mut metadata_log, chat_log: &mut chat_log});
            let mut chat = StatelessChat::new(fake_chat, fake_storage);
            chat.send_message(Message::user("fake user message")).await.unwrap();
            chat.archive_chat().await.unwrap();
        }
        assert_eq!(metadata_log, vec![
            ChatMetadata{
                chat_state: ChatState::Working
            },
            ChatMetadata{
                chat_state: ChatState::Ready
            },
            ChatMetadata{
                chat_state: ChatState::Archived
            }
        ]);
        assert_eq!(chat_log, vec![
            Message::user("fake user message"),
            Message::assistant("fake message")
        ]);
    }
}

