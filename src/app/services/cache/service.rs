use std::collections::HashMap;
use std::sync::Arc;

use redis::aio::ConnectionManager;
use redis::{Client, FromRedisValue, ToRedisArgs, Value as RedisValue};
use serde::Serialize;

use crate::app::models::session::Session;
use crate::app::services::traits::session_storage::SessionStorage;
use crate::config::redis_config::RedisConfig;

use super::backend::{CacheBackend, MemoryBackend, RedisBackend};
use super::common::CacheServiceType;
use super::error::CacheServiceError;

#[derive(Clone)]
pub struct RedisCacheService {
    backend: Arc<dyn CacheBackend>,
}

impl std::fmt::Debug for RedisCacheService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedisCacheService").finish()
    }
}

impl RedisCacheService {
    pub async fn new(service_type: CacheServiceType) -> Result<Self, CacheServiceError> {
        let redis_config = RedisConfig::new();
        let database = match service_type {
            CacheServiceType::Session => redis_config.session_database,
            CacheServiceType::Google => redis_config.google_database,
            CacheServiceType::User => redis_config.user_database,
            CacheServiceType::Facebook => redis_config.facebook_database,
            CacheServiceType::CdkPlatform => redis_config.cdk_platform_auth_database,
        };
        let client = Client::open(redis_config.get_redis_url(database))?;
        let manager = ConnectionManager::new(client).await?;
        Ok(Self::with_backend(Arc::new(RedisBackend::new(manager))))
    }

    pub fn with_backend(backend: Arc<dyn CacheBackend>) -> Self {
        RedisCacheService { backend }
    }

    /// Cache which keeps data in memory, for tests
    pub fn in_memory() -> Self {
        Self::with_backend(Arc::new(MemoryBackend::new()))
    }

    fn decode<T: FromRedisValue>(bytes: Vec<u8>) -> Result<T, CacheServiceError> {
        Ok(T::from_redis_value(&RedisValue::Data(bytes))?)
    }

    pub fn struct_to_cache_string<T: Serialize>(data: &T) -> Result<String, serde_json::Error> {
        serde_json::to_string::<T>(data)
    }

    pub async fn set(&self, key: &str, items: (&str, String)) -> Result<(), CacheServiceError> {
        self.backend.hset(key, items.0, items.1).await
    }

    pub async fn get_all_set_values(
        &self,
        key: &str,
    ) -> Result<HashMap<String, String>, CacheServiceError> {
        self.backend.hgetall(key).await
    }

    pub async fn delete_values(&self, keys: Vec<String>) -> Result<(), CacheServiceError> {
        self.backend.del(&keys).await
    }

    pub async fn delete_set_values(
        &self,
        hset_key: &str,
        keys: Vec<String>,
    ) -> Result<(), CacheServiceError> {
        self.backend.hdel(hset_key, &keys).await
    }

    pub async fn get_value<T>(&self, key: &str) -> Result<Option<T>, CacheServiceError>
    where
        T: FromRedisValue,
    {
        self.backend.get(key).await?.map(Self::decode).transpose()
    }

    pub async fn get_values<T>(
        &self,
        keys: Vec<String>,
    ) -> Result<Vec<Option<T>>, CacheServiceError>
    where
        T: FromRedisValue,
    {
        self.backend
            .mget(&keys)
            .await?
            .into_iter()
            .map(|v| v.map(Self::decode).transpose())
            .collect()
    }

    // means that data argument impl its own ToRedisArgs logic
    pub async fn set_data_with_ttl<T>(
        &self,
        key: &str,
        data: T,
        seconds: u64,
    ) -> Result<(), CacheServiceError>
    where
        T: ToRedisArgs + Send + Sync,
    {
        let value = data.to_redis_args().into_iter().next().unwrap_or_default();
        self.backend.set_ex(key, value, seconds).await
    }

    pub async fn set_value_with_ttl<T>(
        &self,
        key: &str,
        data: &T,
        seconds: u64,
    ) -> Result<(), CacheServiceError>
    where
        T: Serialize + Sync,
    {
        let value = serde_json::to_vec(data)?;
        self.backend.set_ex(key, value, seconds).await
    }
}

impl SessionStorage for RedisCacheService {
    async fn load(&self, key: &str) -> Result<Option<Session>, CacheServiceError> {
        self.get_value::<Session>(&Session::get_session_key(key)).await
    }

    async fn set(&self, session: &Session, ttl: u64) -> Result<(), CacheServiceError> {
        let session_key = Session::get_session_key(&session.id);
        self.set_value_with_ttl(&session_key, session, ttl).await
    }
}
