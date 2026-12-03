use redis::RedisError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CacheServiceError {
    #[error("Redis error")]
    RedisError(#[from] RedisError),

    #[error("SerdeJson error")]
    SerdeJsonError(#[from] serde_json::Error),
}
