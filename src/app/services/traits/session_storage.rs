use crate::app::{models::session::Session, services::cache::error::CacheServiceError};

#[allow(async_fn_in_trait)]
pub trait SessionStorage {
    async fn load(&self, key: &str) -> Result<Option<Session>, CacheServiceError>;
    async fn set(&self, session: &Session, ttl: u64) -> Result<(), CacheServiceError>;
}
