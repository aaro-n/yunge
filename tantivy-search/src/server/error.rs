//! Stable error envelope for the HTTP shell.
//!
//! RFC 9457 body with the project's stable `code` and a correlation
//! `request_id`. Internal details go to logs, never to the response.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use problem_details::ProblemDetails;
use serde::Serialize;

use crate::server::request_id::next_request_id;

/// Extended fields flattened into the problem details object.
#[derive(Debug, Clone, Serialize)]
pub struct ErrorExt {
    pub code: &'static str,
    pub request_id: String,
}

/// Errors that can cross the HTTP boundary.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("route not found")]
    NotFound,
    #[error("index is not ready")]
    IndexNotReady,
    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    fn status(&self) -> StatusCode {
        match self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::IndexNotReady => StatusCode::SERVICE_UNAVAILABLE,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn code(&self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::IndexNotReady => "index_not_ready",
            Self::Internal(_) => "internal",
        }
    }

    fn title(&self) -> &'static str {
        match self {
            Self::NotFound => "Not Found",
            Self::IndexNotReady => "Index Not Ready",
            Self::Internal(_) => "Internal Server Error",
        }
    }

    fn detail(&self) -> &'static str {
        match self {
            Self::NotFound => "the requested route does not exist",
            Self::IndexNotReady => "no active index generation is available",
            Self::Internal(_) => "an internal error occurred",
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        if let Self::Internal(reason) = &self {
            tracing::error!(error = %reason, "internal error");
        }

        ProblemDetails::from_status_code(self.status())
            .with_title(self.title())
            .with_detail(self.detail())
            .with_extensions(ErrorExt {
                code: self.code(),
                request_id: next_request_id(),
            })
            .into_response()
    }
}
