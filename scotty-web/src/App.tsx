import React, { useState, useRef, useEffect } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { Prism as SyntaxHighlighter } from 'react-syntax-highlighter';
import { oneDark } from 'react-syntax-highlighter/dist/esm/styles/prism';
import './App.css';


type Author = 'user' | 'assistant';

type MessageContent = {
  type: 'text';
  text: string;
};

type Message = {
  role: Author;
  content: MessageContent[];
};

type ChatMessage = {
  message: Message;
};

type Chat = {
  id: string;
  name?: string;
};

function ChatList({ chats, selectedChatId, onSelect }: {
  chats: Chat[];
  selectedChatId: string | null;
  onSelect: (id: string) => void;
}) {
  return (
    <div className="chat-list">
      <ul>
        {chats.map(chat => (
          <li
            key={chat.id}
            className={chat.id === selectedChatId ? 'selected' : ''}
            onClick={() => onSelect(chat.id)}
          >
            {chat.name || chat.id}
          </li>
        ))}
      </ul>
    </div>
  );
}

interface ChatWindowProps {
  chat: Chat | undefined;
  messages: ChatMessage[];
  onSend: (msg: string) => void;
  chatState?: 'Ready' | 'Working' | 'Stopped' | 'Archived';
}

const ChatWindow: React.FC<ChatWindowProps> = ({ chat, messages, onSend, chatState }) => {
  const [input, setInput] = useState('');
  const messagesEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages]);

  if (!chat) {
    return <div className="chat-window empty">Select a chat</div>;
  }

  const handleSend = (e: React.FormEvent) => {
    e.preventDefault();
    if (input.trim()) {
      onSend(input.trim());
      setInput('');
    }
  };

  return (
    <div className="chat-window">
      <h2>{chat.name || chat.id}</h2>
      <div className="messages">
        {messages.map((chatMsg, idx) => (
          <div
            key={idx}
            className={`message ${chatMsg.message.role}`}
            title={chatMsg.message.role === 'user' ? 'User' : 'Assistant'}
          >
            <span className="author">{chatMsg.message.role === 'user' ? '🧑' : '🤖'}</span>
            {chatMsg.message.content.map((c, i) => (
              <div className="markdown-block">
                <ReactMarkdown
                  key={i}
                  remarkPlugins={[remarkGfm]}
                  components={{
                    code({node, inline, className, children, ...props}: any) {
                      const match = /language-(\w+)/.exec(className || '');
                      return !inline && match ? (
                        <SyntaxHighlighter
                          style={oneDark}
                          language={match[1]}
                          PreTag="div"
                          {...props}
                        >
                          {String(children).replace(/\n$/, '')}
                        </SyntaxHighlighter>
                      ) : (
                        <code className={className} {...props}>
                          {children}
                        </code>
                      );
                    }
                  }}
                >
                  {c.text}
                </ReactMarkdown>
              </div>
            ))}
          </div>
        ))}
        <div ref={messagesEndRef} />
      </div>
      <form className="input-form" onSubmit={handleSend}>
        <input
          type="text"
          value={input}
          onChange={e => setInput(e.target.value)}
          placeholder="Message here..."
          disabled={chatState === 'Archived' || chatState === 'Working'}
        />
        {chatState === 'Ready' && (
          <button type="submit">Send</button>
        )}
        {chatState === 'Working' && (
          <button type="button" disabled style={{ position: 'relative' }}>
            <span className="loader" style={{ marginRight: 8 }} />
            Stop
          </button>
        )}
        {chatState === 'Archived' && (
          <button type="button" disabled>Archived</button>
        )}
      </form>
    </div>
  );
}

function getAssistantReply(userMessage: string): ChatMessage {
  let reply = '';
  if (userMessage.toLowerCase().includes('hello')) reply = 'Hello';
  else if (userMessage.toLowerCase().includes('How is your deals')) reply = 'Good';
  else reply = 'Default';
  return {
    message: {
      role: 'assistant',
      content: [{ type: 'text', text: reply }]
    }
  };
}

function App() {
  const [chats, setChats] = useState<Chat[]>([]);
  const [selectedChatId, setSelectedChatId] = useState<string | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [chatMetadata, setChatMetadata] = useState<{ id: string; state: 'Ready' | 'Working' | 'Stopped' | 'Archived' } | null>(null);

  useEffect(() => {
    fetch('/api/v1/chats')
      .then(res => res.json())
      .then(data => {
        if (Array.isArray(data.chats)) {
          setChats(data.chats.map((c: any, _: number) => ({
            id: String(c.id),
            name: c.name || `Chat: ${c.id}`
          })));
        } else {
          setChats([]);
        }
      })
      .catch(() => setChats([]));
  }, []);

  useEffect(() => {
    if (!selectedChatId) {
      setMessages([]);
      setChatMetadata(null);
      return;
    }
    fetch(`/api/v1/chat/metadata/${selectedChatId}`)
      .then(res => res.json())
      .then(data => {
        setChatMetadata(data);
      })
      .catch(() => setChatMetadata(null));
    fetch(`/api/v1/chat/messages/${selectedChatId}`)
      .then(res => res.json())
      .then(data => {
        if (Array.isArray(data.messages)) {
          setMessages(data.messages.map((m: any) =>
            m.message
              ? { message: { role: m.message.role, content: m.message.content } }
              : { message: { role: m.role, content: m.content } }
          ));
        } else {
          setMessages([]);
        }
      })
      .catch(() => {
        setMessages([]);
      });
  }, [selectedChatId]);

  // Polling chat metadata
  useEffect(() => {
    if (!selectedChatId) return;
    let interval: NodeJS.Timeout | undefined;
    const poll = () => {
      fetch(`/api/v1/chat/metadata/${selectedChatId}`)
        .then((res: Response) => res.json())
        .then((data: { id: string; state: 'Ready' | 'Working' | 'Stopped' | 'Archived' }) => {
          setChatMetadata(data);
        })
        .catch(() => {});
    };
    // Only poll if not archived
    if (chatMetadata?.state !== 'Archived') {
      interval = setInterval(poll, 2000);
    }
    return () => {
      if (interval) clearInterval(interval);
    };
  }, [selectedChatId, chatMetadata?.state]);


  const selectedChat = chats.find(chat => chat.id === selectedChatId);

  const handleSend = (msg: string) => {
    if (!chatMetadata || chatMetadata.state !== 'Ready') return;
    const userMsg: ChatMessage = {
      message: {
        role: 'user',
        content: [{ type: 'text', text: msg }]
      }
    };
    setMessages(prev => [...prev, userMsg]);
    setTimeout(() => {
      setMessages(prev => [...prev, getAssistantReply(msg)]);
    }, 800);
  };

  return (
    <div className="app-container">
      <ChatList
        chats={chats}
        selectedChatId={selectedChatId}
        onSelect={setSelectedChatId}
      />
      <ChatWindow chat={selectedChat} messages={messages} onSend={handleSend} chatState={chatMetadata?.state} />
    </div>
  );
}

export default App;
