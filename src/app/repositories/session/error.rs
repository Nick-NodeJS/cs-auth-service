use thiserror::Error;

use crate::app::services::cache::error::CacheServiceError;

#[derive(Debug, Error)]
pub enum SessionRepositoryError {
    #[error("CacheService error")]
    CacheServiceError(#[from] CacheServiceError),

    #[error("SerdeJson error")]
    SerdeJsonError(#[from] serde_json::Error),
}
