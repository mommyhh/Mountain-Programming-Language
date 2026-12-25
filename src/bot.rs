//! Platform-neutral bot framework primitives.
//!
//! Concrete adapters must implement PlatformAdapter against a real service API.
//! This module intentionally contains no pretend network implementation.
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageEvent {
    pub platform: String,
    pub message_id: String,
    pub channel_id: String,
    pub author_id: String,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutgoingMessage {
    pub channel_id: String,
    pub content: String,
}

pub trait PlatformAdapter: Send + Sync {
    fn platform_id(&self) -> &'static str;
    async fn send_message(&self, message: OutgoingMessage) -> Result<String, String>;
}

#[derive(Clone, Debug)]
pub struct CommandContext {
    pub platform: String,
    pub channel_id: String,
    pub author_id: String,
    pub command: String,
}

pub type CommandHandler = fn(&CommandContext, &[String]) -> Result<String, String>;

#[derive(Default)]
pub struct CommandRegistry {
    prefix: String,
    commands: HashMap<String, CommandHandler>,
}

impl CommandRegistry {
    pub fn new(prefix: impl Into<String>) -> Self {
        Self { prefix: prefix.into(), commands: HashMap::new() }
    }

    pub fn register(&mut self, name: impl Into<String>, handler: CommandHandler) -> Result<(), String> {
        let name = name.into().to_ascii_lowercase();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err("command names may contain only letters, numbers, '_' and '-'".into());
        }
        if self.commands.insert(name.clone(), handler).is_some() {
            return Err(format!("command '{name}' is already registered"));
        }
        Ok(())
    }

    pub fn dispatch(&self, event: &MessageEvent) -> Result<Option<OutgoingMessage>, String> {
        let Some(body) = event.content.strip_prefix(&self.prefix) else { return Ok(None); };
        let mut parts = body.split_whitespace();
        let Some(name) = parts.next() else { return Ok(None); };
        let name = name.to_ascii_lowercase();
        let Some(handler) = self.commands.get(&name) else { return Ok(None); };
        let context = CommandContext {
            platform: event.platform.clone(),
            channel_id: event.channel_id.clone(),
            author_id: event.author_id.clone(),
            command: name,
        };
        let args = parts.map(str::to_owned).collect::<Vec<_>>();
        let response = handler(&context, &args)?;
        Ok(Some(OutgoingMessage { channel_id: event.channel_id.clone(), content: response }))
    }
}

pub struct Bot<A: PlatformAdapter> {
    adapter: A,
    commands: CommandRegistry,
}

impl<A: PlatformAdapter> Bot<A> {
    pub fn new(adapter: A, prefix: impl Into<String>) -> Self {
        Self { adapter, commands: CommandRegistry::new(prefix) }
    }

    pub fn commands_mut(&mut self) -> &mut CommandRegistry { &mut self.commands }
    pub fn adapter(&self) -> &A { &self.adapter }

    pub async fn handle_message(&self, event: &MessageEvent) -> Result<Option<String>, String> {
        if event.platform != self.adapter.platform_id() {
            return Err(format!("event platform '{}' does not match adapter '{}'", event.platform, self.adapter.platform_id()));
        }
        match self.commands.dispatch(event)? {
            Some(message) => self.adapter.send_message(message).await.map(Some),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockAdapter { sent: std::sync::Mutex<Vec<OutgoingMessage>> }
    impl PlatformAdapter for MockAdapter {
        fn platform_id(&self) -> &'static str { "mock" }
        async fn send_message(&self, message: OutgoingMessage) -> Result<String, String> {
            self.sent.lock().map_err(|e| e.to_string())?.push(message);
            Ok("mock-message-id".into())
        }
    }
    fn ping(ctx: &CommandContext, args: &[String]) -> Result<String, String> {
        Ok(format!("pong:{}:{}", ctx.author_id, args.join(",")))
    }

    #[tokio::test]
    async fn routes_commands_through_platform_adapter() {
        let adapter = MockAdapter::default();
        let mut bot = Bot::new(adapter, "!");
        bot.commands_mut().register("ping", ping).unwrap();
        let event = MessageEvent {
            platform: "mock".into(), message_id: "1".into(), channel_id: "general".into(),
            author_id: "user-1".into(), content: "!ping a b".into(),
        };
        assert_eq!(bot.handle_message(&event).await.unwrap(), Some("mock-message-id".into()));
    }

    #[tokio::test]
    async fn ignores_non_commands_and_rejects_wrong_platform() {
        let adapter = MockAdapter::default();
        let mut bot = Bot::new(adapter, "!");
        bot.commands_mut().register("ping", ping).unwrap();
        let mut event = MessageEvent {
            platform: "mock".into(), message_id: "1".into(), channel_id: "c".into(),
            author_id: "u".into(), content: "hello".into(),
        };
        assert_eq!(bot.handle_message(&event).await.unwrap(), None);
        event.platform = "discord".into();
        assert!(bot.handle_message(&event).await.is_err());
    }

    #[test]
    fn rejects_duplicate_and_invalid_commands() {
        let mut commands = CommandRegistry::new("!");
        commands.register("ping", ping).unwrap();
        assert!(commands.register("ping", ping).is_err());
        assert!(commands.register("not valid", ping).is_err());
    }
}
