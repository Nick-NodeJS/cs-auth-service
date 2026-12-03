use mongodb::bson::ser::Error as MongoDBBsonError;
use redis::RedisError;
use thiserror::Error;

use crate::app::services::cache::error::CacheServiceError;

#[derive(Debug, Error)]
pub enum UserRepositoryError {
    #[error("MongoDBError error")]
    MongoDBError(#[from] mongodb::error::Error),

    #[error("MongoDBBsonError error")]
    MongoDBBsonError(#[from] MongoDBBsonError),

    #[error("MongoDBBsonDeError error")]
    MongoDBBsonDeError(#[from] mongodb::bson::de::Error),

    #[error("Redis error")]
    RedisError(#[from] RedisError),

    #[error("UpdateUser error")]
    UpdateUserError,

    #[error("CacheService error")]
    CacheServiceError(#[from] CacheServiceError),

    #[error("SerdeJson error")]
    SerdeJsonError(#[from] serde_json::Error),
}

impl UserRepositoryError {
    /// true when a backing store (MongoDB or Redis) is not reachable or failed
    pub fn is_unavailable(&self) -> bool {
        matches!(
            self,
            Self::MongoDBError(_) | Self::RedisError(_) | Self::CacheServiceError(_)
        )
    }
}
