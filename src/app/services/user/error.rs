use thiserror::Error;

use crate::app::{
    repositories::{session::error::SessionRepositoryError, user::error::UserRepositoryError},
    services::{
        cache::error::CacheServiceError, session::error::SessionServiceError,
        storage::error::StorageServiceError,
    },
};

#[derive(Debug, Error)]
pub enum UserServiceError {
    #[error("UserRepository error")]
    UserRepositoryError(#[from] UserRepositoryError),

    #[error("SessionService error")]
    SessionServiceError(#[from] SessionServiceError),

    #[error("CacheService error")]
    CacheServiceError(#[from] CacheServiceError),

    #[error("StorageService error")]
    StorageServiceError(#[from] StorageServiceError),
}

impl UserServiceError {
    /// true when a backing store (MongoDB or Redis) is not reachable or failed
    pub fn is_unavailable(&self) -> bool {
        match self {
            Self::UserRepositoryError(err) => err.is_unavailable(),
            Self::SessionServiceError(SessionServiceError::SessionRepositoryError(
                SessionRepositoryError::CacheServiceError(_),
            )) => true,
            Self::CacheServiceError(_) | Self::StorageServiceError(_) => true,
            _ => false,
        }
    }
}
