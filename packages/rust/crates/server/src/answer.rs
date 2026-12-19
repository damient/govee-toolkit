//! The error answers that every route shares.

use std::io;

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::stats;

/// An answer 500 enters the statistics of the server: `stats/mod.rs`.
#[track_caller]
pub(crate) fn refuse(status: StatusCode, error: &str) -> Response {
    if status == StatusCode::INTERNAL_SERVER_ERROR {
        stats::fault(error, std::panic::Location::caller());
    }
    (status, Json(serde_json::json!({ "error": error }))).into_response()
}

/// A walk that a light did not take. The code is the one of a transport
/// `Unreachable`, so a client explains both the same way.
pub(crate) fn unanswered(error: &str) -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(serde_json::json!({ "error": error, "code": "unreachable" })),
    )
        .into_response()
}

#[track_caller]
pub(crate) fn refuse_io(error: &io::Error) -> Response {
    let status = if error.kind() == io::ErrorKind::InvalidData {
        StatusCode::CONFLICT
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    };
    refuse(status, &error.to_string())
}
