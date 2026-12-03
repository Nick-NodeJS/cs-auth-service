use std::collections::HashMap;

use anyhow::Result;

use redis::aio::ConnectionManager;
use redis::{AsyncCommands, Client, Cmd};
use redis::{FromRedisValue, ToRedisArgs};
use serde::Serialize;

use crate::app::models::session::Session;
use crate::app::services::traits::session_storage::SessionStorage;
use crate::config::redis_config::RedisConfig;

use super::common::CacheServiceType;
use super::error::CacheServiceError;

#[derive(Clone)]
pub struct RedisCacheService {
    manager: ConnectionManager,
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
        Ok(RedisCacheService { manager })
    }

    fn connection(&self) -> ConnectionManager {
        self.manager.clone()
    }

    pub fn struct_to_cache_string<T: Serialize>(data: &T) -> Result<String, serde_json::Error> {
        serde_json::to_string::<T>(data)
    }

    pub async fn set(&self, key: &str, items: (&str, String)) -> Result<(), CacheServiceError> {
        let mut connection = self.connection();
        let _: () = connection.hset(key, items.0, items.1).await?;
        Ok(())
    }

    pub async fn get_all_set_values(
        &self,
        key: &str,
    ) -> Result<HashMap<String, String>, CacheServiceError> {
        let mut connection = self.connection();
        let result: HashMap<String, String> = connection.hgetall(key).await?;
        Ok(result)
    }

    pub async fn delete_values(&self, keys: Vec<String>) -> Result<(), CacheServiceError> {
        let mut connection = self.connection();
        let mut cmd = Cmd::new();
        cmd.arg("DEL");
        for key in keys {
            cmd.arg(&key);
        }
        cmd.query_async::<_, ()>(&mut connection).await?;
        Ok(())
    }

    pub async fn delete_set_values(
        &self,
        hset_key: &str,
        keys: Vec<String>,
    ) -> Result<(), CacheServiceError> {
        let mut connection = self.connection();
        let mut cmd = Cmd::new();
        cmd.arg("HDEL").arg(hset_key);
        for key in keys {
            cmd.arg(&key);
        }
        cmd.query_async::<_, ()>(&mut connection).await?;
        Ok(())
    }

    pub async fn get_value<T>(&self, key: &str) -> Result<Option<T>, CacheServiceError>
    where
        T: FromRedisValue,
    {
        let mut connection = self.connection();
        let value: Option<T> = connection.get(key).await?;
        Ok(value)
    }

    pub async fn get_values<T>(&self, keys: Vec<String>) -> Result<Vec<Option<T>>, CacheServiceError>
    where
        T: FromRedisValue,
    {
        let mut connection = self.connection();
        let values: Vec<Option<T>> = connection.mget(keys).await?;
        Ok(values)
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
        let mut connection = self.connection();
        let _: () = connection.set_ex(key, data, seconds).await?;
        Ok(())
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
        let mut connection = self.connection();
        let value = serde_json::to_string::<T>(data)?;
        let _: () = connection.set_ex(key, value, seconds).await?;
        Ok(())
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
