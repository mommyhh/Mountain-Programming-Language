//! Async HTTP client primitives for Mountain programs.
use reqwest::{Client, Method};
use serde_json::Value;

#[derive(Clone)]
pub struct HttpClient { client: Client, base_url: Option<String> }

impl HttpClient {
    pub fn new() -> Result<Self, String> {
        let client = Client::builder().user_agent(concat!("Mountain/", env!("CARGO_PKG_VERSION")))
            .build().map_err(|e| format!("cannot create HTTP client: {e}"))?;
        Ok(Self { client, base_url: None })
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self, String> {
        let mut client = Self::new()?;
        let base = base_url.into();
        if !(base.starts_with("http://") || base.starts_with("https://")) {
            return Err("HTTP base URL must use http:// or https://".into());
        }
        client.base_url = Some(base.trim_end_matches('/').to_owned());
        Ok(client)
    }

    fn resolve(&self, path: &str) -> Result<String, String> {
        if path.starts_with("https://") || path.starts_with("http://") { return Ok(path.to_owned()); }
        self.base_url.as_ref().map(|base| format!("{base}/{}", path.trim_start_matches('/')))
            .ok_or_else(|| "relative HTTP paths require a configured base URL".into())
    }

    async fn request(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Value, String> {
        let url = self.resolve(path)?;
        let mut request = self.client.request(method, url);
        if let Some(json) = body { request = request.json(json); }
        let response = request.send().await.map_err(|e| format!("HTTP request failed: {e}"))?;
        let status = response.status();
        let text = response.text().await.map_err(|e| format!("HTTP response read failed: {e}"))?;
        if !status.is_success() { return Err(format!("HTTP {}: {}", status.as_u16(), text)); }
        if text.is_empty() { return Ok(Value::Null); }
        serde_json::from_str(&text).map_err(|e| format!("HTTP response was not valid JSON: {e}"))
    }

    pub async fn get_json(&self, path: &str) -> Result<Value, String> {
        self.request(Method::GET, path, None).await
    }

    pub async fn post_json(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.request(Method::POST, path, Some(body)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relative_paths_need_a_base_url() {
        let client = HttpClient::new().unwrap();
        assert!(client.resolve("/health").is_err());
        let client = HttpClient::with_base_url("https://example.test/api/").unwrap();
        assert_eq!(client.resolve("/health").unwrap(), "https://example.test/api/health");
        assert!(HttpClient::with_base_url("file:///tmp").is_err());
    }
}
