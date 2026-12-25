//! Transport-independent web application routing primitives.
//! A real HTTP server transport is a separate runtime integration.
use std::{collections::HashMap, net::SocketAddr, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn text(status: u16, body: impl Into<String>) -> Self {
        let mut headers = HashMap::new();
        headers.insert("content-type".into(), "text/plain; charset=utf-8".into());
        Self { status, headers, body: body.into().into_bytes() }
    }
    pub fn json(status: u16, body: impl Into<Vec<u8>>) -> Self {
        let mut headers = HashMap::new();
        headers.insert("content-type".into(), "application/json".into());
        Self { status, headers, body: body.into() }
    }
}

pub type Handler = fn(&Request, &HashMap<String, String>) -> Response;
pub type Middleware = fn(&Request) -> Result<(), Response>;

struct Route {
    method: String,
    pattern: String,
    handler: Handler,
}

#[derive(Default)]
pub struct Router {
    routes: Vec<Route>,
    middleware: Vec<Middleware>,
}

impl Router {
    pub fn new() -> Self { Self::default() }

    pub fn middleware(&mut self, middleware: Middleware) { self.middleware.push(middleware); }

    pub fn route(&mut self, method: impl Into<String>, pattern: impl Into<String>, handler: Handler) -> Result<(), String> {
        let method = method.into().to_ascii_uppercase();
        let pattern = pattern.into();
        if !pattern.starts_with('/') { return Err("route patterns must start with '/'".into()); }
        if self.routes.iter().any(|r| r.method == method && r.pattern == pattern) {
            return Err(format!("route already registered: {method} {pattern}"));
        }
        self.routes.push(Route { method, pattern, handler });
        Ok(())
    }

    pub fn get(&mut self, path: impl Into<String>, handler: Handler) -> Result<(), String> {
        self.route("GET", path, handler)
    }

    pub fn post(&mut self, path: impl Into<String>, handler: Handler) -> Result<(), String> {
        self.route("POST", path, handler)
    }

    /// Serve this router over real HTTP. Request bodies are capped at 2 MiB.
    pub async fn serve(self, address: SocketAddr) -> Result<(), String> {
        use axum::{body::{to_bytes, Body}, extract::State, http::{Response as HttpResponse, StatusCode}, response::IntoResponse, routing::any, Router as AxumRouter};
        let state = Arc::new(self);
        async fn dispatch(State(router): State<Arc<Router>>, request: axum::extract::Request) -> impl IntoResponse {
            let (parts, body) = request.into_parts();
            let bytes = match to_bytes(body, 2 * 1024 * 1024).await {
                Ok(bytes) => bytes.to_vec(),
                Err(_) => return HttpResponse::builder().status(StatusCode::PAYLOAD_TOO_LARGE).body(Body::from("Request body too large")).unwrap(),
            };
            let headers = parts.headers.iter().filter_map(|(key, value)| value.to_str().ok().map(|v| (key.as_str().to_ascii_lowercase(), v.to_owned()))).collect();
            let request = Request { method: parts.method.to_string(), path: parts.uri.path().to_owned(), headers, body: bytes };
            let response = router.handle(&request);
            let status = StatusCode::from_u16(response.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            let mut builder = HttpResponse::builder().status(status);
            for (key, value) in response.headers { builder = builder.header(key, value); }
            builder.body(Body::from(response.body)).unwrap_or_else(|_| HttpResponse::new(Body::from("Internal Server Error")))
        }
        let app = AxumRouter::new().fallback(any(dispatch)).with_state(state);
        let listener = tokio::net::TcpListener::bind(address).await.map_err(|e| format!("HTTP bind failed: {e}"))?;
        axum::serve(listener, app).await.map_err(|e| format!("HTTP server failed: {e}"))
    }

    pub fn handle(&self, request: &Request) -> Response {
        for middleware in &self.middleware {
            if let Err(response) = middleware(request) { return response; }
        }
        let method = request.method.to_ascii_uppercase();
        for route in &self.routes {
            if route.method != method { continue; }
            if let Some(params) = match_path(&route.pattern, &request.path) {
                return (route.handler)(request, &params);
            }
        }
        Response::text(404, "Not Found")
    }
}

fn match_path(pattern: &str, path: &str) -> Option<HashMap<String, String>> {
    let expected = pattern.trim_matches('/').split('/').collect::<Vec<_>>();
    let actual = path.trim_matches('/').split('/').collect::<Vec<_>>();
    if expected.len() != actual.len() { return None; }
    let mut params = HashMap::new();
    for (want, got) in expected.into_iter().zip(actual) {
        if let Some(name) = want.strip_prefix(':') {
            if name.is_empty() { return None; }
            params.insert(name.to_owned(), got.to_owned());
        } else if want != got { return None; }
    }
    Some(params)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hello(_: &Request, _: &HashMap<String, String>) -> Response { Response::text(200, "hello") }
    fn user(req: &Request, params: &HashMap<String, String>) -> Response {
        let id = params.get("id").cloned().unwrap_or_default();
        Response::text(200, format!("{}:{id}", req.method))
    }
    fn deny(_: &Request) -> Result<(), Response> { Err(Response::text(403, "Forbidden")) }
    fn request(method: &str, path: &str) -> Request {
        Request { method: method.into(), path: path.into(), headers: HashMap::new(), body: Vec::new() }
    }

    #[test]
    fn dispatches_static_and_parameter_routes() {
        let mut router = Router::new();
        router.get("/", hello).unwrap();
        router.get("/users/:id", user).unwrap();
        assert_eq!(router.handle(&request("GET", "/")).status, 200);
        assert_eq!(router.handle(&request("GET", "/users/42")).body, b"GET:42");
        assert_eq!(router.handle(&request("POST", "/")).status, 404);
    }

    #[test]
    fn middleware_can_reject_requests() {
        let mut router = Router::new();
        router.get("/", hello).unwrap();
        router.middleware(deny);
        assert_eq!(router.handle(&request("GET", "/")).status, 403);
    }

    #[test]
    fn rejects_duplicate_routes() {
        let mut router = Router::new();
        router.get("/", hello).unwrap();
        assert!(router.get("/", hello).is_err());
    }
}
