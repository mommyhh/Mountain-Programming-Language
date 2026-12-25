//! Yapper.website Bot API adapter.
//! Contract verified against the public yapperpy SDK repository.
use reqwest::{Client, Response};
use serde_json::{json, Value};

const API_BASE: &str = "https://bots.yapper.website/api/bot/v1";

#[derive(Clone)]
pub struct YapperClient {
    http: Client,
    token: String,
    api_base: String,
}

impl YapperClient {
    pub fn new(token: impl Into<String>) -> Result<Self, String> {
        Self::with_api_base(token, API_BASE)
    }

    pub fn with_api_base(token: impl Into<String>, api_base: impl Into<String>) -> Result<Self, String> {
        let token = token.into();
        if token.trim().is_empty() { return Err("Yapper bot token cannot be empty".into()); }
        let http = Client::builder().user_agent(concat!("Mountain/", env!("CARGO_PKG_VERSION")))
            .build().map_err(|e| format!("cannot create HTTP client: {e}"))?;
        Ok(Self { http, token, api_base: api_base.into().trim_end_matches('/').to_owned() })
    }

    async fn checked(response: Response) -> Result<Value, String> {
        let status = response.status();
        let body = response.text().await.map_err(|e| format!("Yapper response read failed: {e}"))?;
        if !status.is_success() {
            return Err(format!("Yapper returned HTTP {}: {}", status.as_u16(), body));
        }
        if body.is_empty() { return Ok(Value::Null); }
        serde_json::from_str(&body).map_err(|e| format!("Yapper returned invalid JSON: {e}"))
    }

    fn auth(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        request.header("Authorization", format!("Bot {}", self.token))
    }

    pub async fn current_bot(&self) -> Result<Value, String> {
        let response = self.auth(self.http.get(format!("{}/me", self.api_base)))
            .send().await.map_err(|e| format!("Yapper identity request failed: {e}"))?;
        Self::checked(response).await
    }

    pub async fn send_message(&self, channel_id: &str, content: &str) -> Result<Value, String> {
        if channel_id.is_empty() { return Err("Yapper channel ID cannot be empty".into()); }
        let response = self.auth(self.http.post(format!("{}/channels/{}/messages", self.api_base, channel_id)))
            .json(&json!({ "content": content }))
            .send().await.map_err(|e| format!("Yapper send message failed: {e}"))?;
        Self::checked(response).await
    }

    /// Replaces the bot's registered slash-command list.
    pub async fn register_commands(&self, commands: &[Value]) -> Result<Value, String> {
        let response = self.auth(self.http.put(format!("{}/commands", self.api_base)))
            .json(&json!({ "commands": commands }))
            .send().await.map_err(|e| format!("Yapper command registration failed: {e}"))?;
        Self::checked(response).await
    }

    /// Long-polls events. Persist the returned last cursor and pass it as after
    /// on the next call to avoid replaying old events.
    pub async fn fetch_events(&self, after: u64, wait_seconds: u8) -> Result<Value, String> {
        let response = self.auth(self.http.get(format!("{}/events", self.api_base)))
            .query(&[("after", after.to_string()), ("wait", wait_seconds.min(25).to_string())])
            .send().await.map_err(|e| format!("Yapper event poll failed: {e}"))?;
        Self::checked(response).await
    }
}

impl crate::bot::PlatformAdapter for YapperClient {
    fn platform_id(&self) -> &'static str { "yapper.website" }
    async fn send_message(&self, message: crate::bot::OutgoingMessage) -> Result<String, String> {
        let result = YapperClient::send_message(self, &message.channel_id, &message.content).await?;
        result.get("message").and_then(|m| m.get("id")).and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| "Yapper message response did not contain message.id".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_token_and_normalizes_base_url() {
        assert!(YapperClient::new("").is_err());
        let client = YapperClient::with_api_base("test-token", "http://127.0.0.1:9002/").unwrap();
        assert_eq!(client.api_base, "http://127.0.0.1:9002");
    }
}
