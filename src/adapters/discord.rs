//! Discord HTTP API adapter.
//! Gateway lifecycle and interaction signature verification are separate features.
use reqwest::{Client, Response};
use serde_json::{json, Value};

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

 
impl crate::bot::PlatformAdapter for DiscordClient {
    fn platform_id(&self) -> &'static str { "discord" }
    async fn send_message(&self, message: crate::bot::OutgoingMessage) -> Result<String, String> {
        let result = DiscordClient::send_message(self, &message.channel_id, &message.content).await?;
        result.get("id").and_then(Value::as_str).map(str::to_owned)
            .ok_or_else(|| "Discord message response did not contain an ID".into())
    }
}
