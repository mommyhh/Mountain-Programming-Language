//! Discord HTTP API adapter.
//! Gateway lifecycle and interaction signature verification are separate features.
use futures_util::{SinkExt, StreamExt};
use reqwest::{Client, Response};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};

const API_BASE: &str = "https://discord.com/api/v10";

#[derive(Clone)]
pub struct DiscordClient {
    http: Client,
    token: String,
    api_base: String,
}

impl DiscordClient {
    pub fn new(token: impl Into<String>) -> Result<Self, String> {
        Self::with_api_base(token, API_BASE)
    }

    pub fn with_api_base(token: impl Into<String>, api_base: impl Into<String>) -> Result<Self, String> {
        let token = token.into();
        if token.trim().is_empty() { return Err("Discord bot token cannot be empty".into()); }
        let http = Client::builder().user_agent(concat!("Mountain/", env!("CARGO_PKG_VERSION")))
            .build().map_err(|e| format!("cannot create HTTP client: {e}"))?;
        Ok(Self { http, token, api_base: api_base.into().trim_end_matches('/').to_owned() })
    }

    async fn checked(response: Response) -> Result<Value, String> {
        let status = response.status();
        let body = response.text().await.map_err(|e| format!("Discord response read failed: {e}"))?;
        if !status.is_success() {
            return Err(format!("Discord returned HTTP {}: {}", status.as_u16(), body));
        }
        if body.is_empty() { return Ok(Value::Null); }
        serde_json::from_str(&body).map_err(|e| format!("Discord returned invalid JSON: {e}"))
    }

    pub async fn current_user(&self) -> Result<Value, String> {
        let response = self.http.get(format!("{}/users/@me", self.api_base))
            .header("Authorization", format!("Bot {}", self.token))
            .send().await.map_err(|e| format!("Discord identity request failed: {e}"))?;
        Self::checked(response).await
    }

    /// Connects to the Discord Gateway, waits for HELLO, sends IDENTIFY,
    /// then returns a stream of dispatch payloads. Reconnect/resume policy is
    /// intentionally owned by the caller.
    pub async fn connect_gateway(&self, intents: u64) -> Result<mpsc::Receiver<Value>, String> {
        let url = "wss://gateway.discord.gg/?v=10&encoding=json";
        let (socket, _) = connect_async(url).await
            .map_err(|e| format!("Discord Gateway connection failed: {e}"))?;
        let (mut write, mut read) = socket.split();
        let hello = read.next().await.ok_or_else(|| "Discord Gateway closed before HELLO".to_string())?
            .map_err(|e| format!("Discord Gateway read failed: {e}"))?;
        let hello: Value = match hello {
            Message::Text(text) => serde_json::from_str(text.as_ref()).map_err(|e| format!("invalid Discord HELLO JSON: {e}"))?,
            _ => return Err("Discord Gateway expected a HELLO text frame".into()),
        };
        if hello.get("op").and_then(Value::as_u64) != Some(10) {
            return Err("Discord Gateway did not send HELLO".into());
        }
        let heartbeat_ms = hello.pointer("/d/heartbeat_interval").and_then(Value::as_u64)
            .ok_or_else(|| "Discord HELLO omitted heartbeat_interval".to_string())?;
        let identify = json!({
            "op": 2,
            "d": {
                "token": self.token,
                "intents": intents,
                "properties": { "$os": std::env::consts::OS, "$browser": "mountain", "$device": "mountain" }
            }
        });
        write.send(Message::Text(identify.to_string().into())).await
            .map_err(|e| format!("Discord IDENTIFY failed: {e}"))?;
        let (tx, rx) = mpsc::channel(128);
        tokio::spawn(async move {
            let mut sequence: Option<u64> = None;
            let mut heartbeat = tokio::time::interval(Duration::from_millis(heartbeat_ms));
            heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tokio::select! {
                    _ = heartbeat.tick() => {
                        let frame = json!({ "op": 1, "d": sequence });
                        if write.send(Message::Text(frame.to_string().into())).await.is_err() { break; }
                    }
                    incoming = read.next() => {
                        let Some(Ok(Message::Text(text))) = incoming else { break; };
                        let Ok(payload) = serde_json::from_str::<Value>(text.as_ref()) else { continue; };
                        if let Some(seq) = payload.get("s").and_then(Value::as_u64) { sequence = Some(seq); }
                        match payload.get("op").and_then(Value::as_u64) {
                            Some(0) => if tx.send(payload).await.is_err() { break; },
                            Some(7) | Some(9) => break,
                            _ => {}
                        }
                    }
                }
            }
        });
        Ok(rx)
    }

    pub async fn send_message(&self, channel_id: &str, content: &str) -> Result<Value, String> {
        if channel_id.is_empty() { return Err("Discord channel ID cannot be empty".into()); }
        let response = self.http.post(format!("{}/channels/{}/messages", self.api_base, channel_id))
            .header("Authorization", format!("Bot {}", self.token))
            .json(&json!({ "content": content }))
            .send().await.map_err(|e| format!("Discord send message failed: {e}"))?;
        Self::checked(response).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_token_and_allows_mock_api_base() {
        assert!(DiscordClient::new("").is_err());
        assert!(DiscordClient::with_api_base("token", "http://127.0.0.1:9001/").is_ok());
    }
}

 

/// Routes a Discord MESSAGE_CREATE dispatch through the shared command router.
pub async fn dispatch_gateway_event(
    bot: &crate::bot::Bot<DiscordClient>,
    payload: &Value,
) -> Result<bool, String> {
    if payload.get("t").and_then(Value::as_str) != Some("MESSAGE_CREATE") { return Ok(false); }
    let data = payload.get("d").unwrap_or(&Value::Null);
    if data.pointer("/author/bot").and_then(Value::as_bool) == Some(true) { return Ok(false); }
    let event = crate::bot::MessageEvent {
        platform: "discord".into(),
        message_id: data.get("id").and_then(Value::as_str).unwrap_or_default().to_owned(),
        channel_id: data.get("channel_id").and_then(Value::as_str).unwrap_or_default().to_owned(),
        author_id: data.pointer("/author/id").and_then(Value::as_str).unwrap_or_default().to_owned(),
        content: data.get("content").and_then(Value::as_str).unwrap_or_default().to_owned(),
    };
    if event.channel_id.is_empty() || event.author_id.is_empty() { return Ok(false); }
    Ok(bot.handle_message(&event).await?.is_some())
}

impl crate::bot::PlatformAdapter for DiscordClient {
    fn platform_id(&self) -> &'static str { "discord" }
    async fn send_message(&self, message: crate::bot::OutgoingMessage) -> Result<String, String> {
        let result = DiscordClient::send_message(self, &message.channel_id, &message.content).await?;
        result.get("id").and_then(Value::as_str).map(str::to_owned)
            .ok_or_else(|| "Discord message response did not contain an ID".into())
    }
}
