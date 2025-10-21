// Chat-related models and contracts

export type Author = 'user' | 'assistant';

export type MessageContent = {
  type: 'text';
  text: string;
};

export type Message = {
  role: Author;
  content: MessageContent[];
};

export type ChatMessage = {
  message: Message;
};

export type Chat = {
  id: string;
  name?: string;
};

export type ChatState = 'Ready' | 'Working' | 'Stopped' | 'Archived';

export interface ChatMetadata {
  id: string;
  state: ChatState;
}
