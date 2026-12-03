use thiserror::Error;

use crate::app::repositories::session::error::SessionRepositoryError;

#[derive(Debug, Error)]
pub enum SessionServiceError {
    #[error("SessionRepository error")]
    SessionRepositoryError(#[from] SessionRepositoryError),

    #[error("SetCookieToResponse error")]
    SetCookieToResponseError,
}
