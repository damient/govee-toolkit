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

/// The code of a transport `Unreachable`: a client explains both alike.
pub(crate) fn unanswered(error: &str) -> Response {
    coded(StatusCode::SERVICE_UNAVAILABLE, "unreachable", error)
}

pub(crate) fn coded(status: StatusCode, code: &str, error: &str) -> Response {
    (
        status,
        Json(serde_json::json!({ "error": error, "code": code })),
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
