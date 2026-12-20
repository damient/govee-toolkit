use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use govee_toolkit::{Category, Error};
use serde_json::json;

/// The match reads `Error::code`, which the SDK keeps stable.
pub(crate) fn status_of(error: &Error) -> StatusCode {
    match error.code() {
        _ if error.is_offline() => StatusCode::SERVICE_UNAVAILABLE,
        "shut_down" | "released" | "stream_closed" | "no_radio" | "port_forbidden" => {
            StatusCode::SERVICE_UNAVAILABLE
        }
        "no_such_target" => StatusCode::NOT_FOUND,
        "target_not_understood" | "ambiguous_target" => StatusCode::BAD_REQUEST,
        "out_of_range" => StatusCode::UNPROCESSABLE_ENTITY,
        "rate_limited" => StatusCode::TOO_MANY_REQUESTS,
        "api" | "provision_refused" => StatusCode::BAD_GATEWAY,
        "config" | "env" | "local_devices" | "catalog_bundle" => StatusCode::INTERNAL_SERVER_ERROR,
        _ => match error.category() {
            Category::Codec => StatusCode::UNPROCESSABLE_ENTITY,
            Category::Config => StatusCode::CONFLICT,
            // `Category` is non-exhaustive.
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        },
    }
}

#[track_caller]
pub(crate) fn failed(error: &Error) -> Response {
    let status = status_of(error);
    let message = error.to_string();
    if status == StatusCode::INTERNAL_SERVER_ERROR {
        crate::stats::fault(&message, std::panic::Location::caller());
    }
    let body = json!({ "error": message, "code": error.code() });
    (status, Json(body)).into_response()
}

#[cfg(test)]
mod tests {
    use govee_toolkit::DeviceId;

    use super::*;

    #[test]
    fn a_device_that_does_not_answer_is_offline_and_answers_503() {
        let error = Error::NoModeAvailable {
            id: DeviceId::new("AA:BB"),
            modes: vec![govee_toolkit::Mode::Lan],
        };
        assert!(error.is_offline());
        assert_eq!(status_of(&error), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[test]
    fn a_host_that_is_down_is_offline_and_answers_503() {
        let error = Error::Transport(govee_toolkit::transport::Error::Io {
            context: "sending to 192.0.2.1:4003".to_owned(),
            source: std::io::ErrorKind::HostUnreachable.into(),
        });
        assert!(error.is_offline());
        assert_eq!(status_of(&error), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[test]
    fn a_radio_that_is_off_answers_503() {
        let error = Error::Transport(govee_toolkit::transport::Error::NoRadio {
            context: "ble: starting a scan".to_owned(),
            source: std::io::Error::other("The device is not ready for use."),
        });
        assert_eq!(status_of(&error), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[test]
    fn a_reply_port_that_the_system_forbids_answers_503() {
        let error = Error::Transport(govee_toolkit::transport::Error::PortForbidden {
            addr: ([0, 0, 0, 0], 4002).into(),
            source: std::io::ErrorKind::PermissionDenied.into(),
        });
        assert_eq!(status_of(&error), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[test]
    fn a_configuration_conflict_answers_409() {
        let error = Error::Configuration(Vec::new());
        assert!(!error.is_offline());
        assert_eq!(status_of(&error), StatusCode::CONFLICT);
    }
}
