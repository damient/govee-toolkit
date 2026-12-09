//! A remote action sends the requests that a Studio tab sends, through the
//! router in process: the checks, the player and the events stay the same.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use serde_json::Value;
use tower::ServiceExt;

use crate::events::CLIENT;

/// The `client` of the events that a remote action causes.
pub(crate) const REMOTE: &str = "remote";

/// A list of basic scenes can hold 256 scenes of 512 lights.
const BODY_MAX: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone)]
pub(crate) struct Api(pub(crate) Router);

/// The status and the `error` of a refused request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refused(pub(crate) StatusCode, pub(crate) String);

impl Api {
    /// A request in process carries no peer, so the share guard admits it.
    pub(crate) async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, Refused> {
        let request = Request::builder()
            .method(method)
            .uri(format!("/api{path}"))
            .header(CLIENT, REMOTE)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .map_err(|e| Refused(StatusCode::BAD_REQUEST, e.to_string()))?;
        let internal = |error: String| Refused(StatusCode::INTERNAL_SERVER_ERROR, error);
        let response = match self.0.clone().oneshot(request).await {
            Ok(response) => response,
            Err(never) => match never {},
        };
        let status = response.status();
        let bytes = to_bytes(response.into_body(), BODY_MAX)
            .await
            .map_err(|e| internal(e.to_string()))?;
        let value: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(value);
        }
        let error = value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or_else(|| status.canonical_reason().unwrap_or("error"));
        Err(Refused(status, error.to_owned()))
    }

    pub(crate) async fn get(&self, path: &str) -> Result<Value, Refused> {
        self.call(Method::GET, path, None).await
    }

    pub(crate) async fn post(&self, path: &str, body: Value) -> Result<Value, Refused> {
        self.call(Method::POST, path, Some(body)).await
    }

    pub(crate) async fn put(&self, path: &str, body: Value) -> Result<Value, Refused> {
        self.call(Method::PUT, path, Some(body)).await
    }
}
