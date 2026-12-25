//! baff.gg REST and Gateway adapter.
//! API contract: https://docs.baff.gg/api-directly
use futures_util::{SinkExt, StreamExt};
use reqwest::{Client, Response};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, http::HeaderValue, Message},
    MaybeTlsStream, WebSocketStream,
};

const API_BASE: &str = "https://baff.gg/api";
const GATEWAY_URL: &str = "wss://baff.gg/api/gateway";

pub type BaffGateway = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Clone)]
pub struct BaffClient {
    http: Client,
    token: String,
    api_base: String,
}

impl BaffClient {
    pub fn new(token: impl Into<String>) -> Result<Self, String> {
        Self::with_api_base(token, API_BASE)
    }

    pub fn with_api_base(token: impl Into<String>, api_base: impl Into<String>) -> Result<Self, String> {
        let token = token.into();
        if token.trim().is_empty() { return Err("baff.gg bot token cannot be empty".into()); }
        let api_base = api_base.into().trim_end_matches('/').to_owned();
        let http = Client::builder().user_agent(concat!("Mountain/", env!("CARGO_PKG_VERSION")))
            .build().map_err(|e| format!("cannot create HTTP client: {e}"))?;
        Ok(Self { http, token, api_base })
    }

    async fn checked(response: Response) -> Result<Value, String> {
        let status = response.status();
        let body = response.text().await.map_err(|e| format!("baff.gg response read failed: {e}"))?;
        if !status.is_success() {
            return Err(format!("baff.gg returned HTTP {}: {}", status.as_u16(), body));
        }
        if body.is_empty() { return Ok(Value::Null); }
        serde_json::from_str(&body).map_err(|e| format!("baff.gg returned invalid JSON: {e}"))
    }

    pub async fn current_user(&self) -> Result<Value, String> {
        let response = self.http.get(format!("{}/auth/me", self.api_base))
            .header("Authorization", format!("Bot {}", self.token))
            .send().await.map_err(|e| format!("baff.gg authentication request failed: {e}"))?;
        Self::checked(response).await
    }

    pub async fn send_message(&self, channel_id: &str, content: &str) -> Result<Value, String> {
        if channel_id.is_empty() { return Err("channel ID cannot be empty".into()); }
        let response = self.http.post(format!("{}/channels/{}/messages", self.api_base, channel_id))
            .header("Authorization", format!("Bot {}", self.token))
            .json(&json!({ "content": content }))
            .send().await.map_err(|e| format!("baff.gg send message failed: {e}"))?;
        Self::checked(response).await
    }

    /// Replaces the application's registered slash-command list.
    pub async fn register_commands(&self, application_id: &str, commands: &[Value]) -> Result<Value, String> {
        if application_id.is_empty() { return Err("application ID cannot be empty".into()); }
        let response = self.http.put(format!("{}/applications/{}/commands", self.api_base, application_id))
            .header("Authorization", format!("Bot {}", self.token))
            .json(commands)
            .send().await.map_err(|e| format!("baff.gg command registration failed: {e}"))?;
        Self::checked(response).await
    }

    /// Interaction callbacks are deliberately unauthenticated per baff.gg's API contract.
    pub async fn respond_interaction(&self, interaction_id: &str, interaction_token: &str, content: &str) -> Result<Value, String> {
        if interaction_id.is_empty() || interaction_token.is_empty() {
            return Err("interaction ID and token cannot be empty".into());
        }
        let response = self.http.post(format!("{}/interactions/{}/{}/callback", self.api_base, interaction_id, interaction_token))
            .json(&json!({ "type": "message", "content": content }))
            .send().await.map_err(|e| format!("baff.gg interaction callback failed: {e}"))?;
        Self::checked(response).await
    }

    /// Opens the authenticated WebSocket gateway. The caller owns event processing,
    /// heartbeat handling, reconnect policy, and graceful shutdown.
    pub async fn connect_gateway(&self) -> Result<BaffGateway, String> {
        let mut request = GATEWAY_URL.into_client_request()
            .map_err(|e| format!("invalid baff.gg gateway request: {e}"))?;
        let value = HeaderValue::from_str(&format!("Bot {}", self.token))
            .map_err(|e| format!("invalid baff.gg authorization header: {e}"))?;
        request.headers_mut().insert("Authorization", value);
        let (socket, _) = connect_async(request).await
            .map_err(|e| format!("baff.gg gateway connection failed: {e}"))?;
        Ok(socket)
    }

    pub async fn next_gateway_event(socket: &mut BaffGateway) -> Result<Option<Value>, String> {
        while let Some(message) = socket.next().await {
            match message.map_err(|e| format!("baff.gg gateway read failed: {e}"))? {
                Message::Text(text) => return serde_json::from_str(text.as_ref()).map(Some)
                    .map_err(|e| format!("invalid baff.gg gateway JSON: {e}")),
                Message::Ping(payload) => socket.send(Message::Pong(payload)).await
                    .map_err(|e| format!("baff.gg gateway pong failed: {e}"))?,
                Message::Close(_) => return Ok(None),
                Message::Binary(_) | Message::Pong(_) | Message::Frame(_) => {}
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_non_empty_bot_token() {
        assert!(BaffClient::new(" ").is_err());
        assert!(BaffClient::new("test-token").is_ok());
    }

    #[test]
    fn supports_local_api_base_for_mock_servers() {
        let client = BaffClient::with_api_base("test-token", "http://127.0.0.1:9000/").unwrap();
        assert_eq!(client.api_base, "http://127.0.0.1:9000");
    }
}



/// Routes a baff.gg MESSAGE_CREATE gateway event through the shared command router.
pub async fn dispatch_gateway_event(
    bot: &crate::bot::Bot<BaffClient>,
    payload: &Value,
) -> Result<bool, String> {
    if payload.get("t").and_then(Value::as_str) != Some("MESSAGE_CREATE") { return Ok(false); }
    let data = payload.get("d").unwrap_or(&Value::Null);
    if data.pointer("/author/bot").and_then(Value::as_bool) == Some(true) { return Ok(false); }
    let event = crate::bot::MessageEvent {
        platform: "baff.gg".into(),
        message_id: data.get("id").and_then(Value::as_str).unwrap_or_default().to_owned(),
        channel_id: data.get("channel_id").and_then(Value::as_str).unwrap_or_default().to_owned(),
        author_id: data.pointer("/author/id").and_then(Value::as_str).unwrap_or_default().to_owned(),
        content: data.get("content").and_then(Value::as_str).unwrap_or_default().to_owned(),
    };
    if event.channel_id.is_empty() || event.author_id.is_empty() { return Ok(false); }
    Ok(bot.handle_message(&event).await?.is_some())
}

impl crate::bot::PlatformAdapter for BaffClient {
    fn platform_id(&self) -> &'static str { "baff.gg" }
    async fn send_message(&self, message: crate::bot::OutgoingMessage) -> Result<String, String> {
        let result = BaffClient::send_message(self, &message.channel_id, &message.content).await?;
        result.get("id").and_then(Value::as_str).map(str::to_owned)
            .ok_or_else(|| "baff.gg message response did not contain an ID".into())
    }
}
