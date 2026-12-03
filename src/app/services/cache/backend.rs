use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use redis::aio::ConnectionManager;
use redis::{AsyncCommands, Cmd};

use super::error::CacheServiceError;

/// Low level key/value storage used by `RedisCacheService`.
/// Works with raw bytes so it stays object safe and easy to fake in tests.
#[async_trait]
pub trait CacheBackend: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, CacheServiceError>;
    async fn mget(&self, keys: &[String]) -> Result<Vec<Option<Vec<u8>>>, CacheServiceError>;
    async fn set_ex(&self, key: &str, value: Vec<u8>, seconds: u64)
        -> Result<(), CacheServiceError>;
    async fn del(&self, keys: &[String]) -> Result<(), CacheServiceError>;
    async fn hset(&self, key: &str, field: &str, value: String) -> Result<(), CacheServiceError>;
    async fn hgetall(&self, key: &str) -> Result<HashMap<String, String>, CacheServiceError>;
    async fn hdel(&self, key: &str, fields: &[String]) -> Result<(), CacheServiceError>;
}

pub struct RedisBackend {
    manager: ConnectionManager,
}

impl RedisBackend {
    pub fn new(manager: ConnectionManager) -> Self {
        Self { manager }
    }

    fn connection(&self) -> ConnectionManager {
        self.manager.clone()
    }
}

#[async_trait]
impl CacheBackend for RedisBackend {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, CacheServiceError> {
        Ok(self.connection().get(key).await?)
    }

    async fn mget(&self, keys: &[String]) -> Result<Vec<Option<Vec<u8>>>, CacheServiceError> {
        Ok(self.connection().mget(keys).await?)
    }

    async fn set_ex(
        &self,
        key: &str,
        value: Vec<u8>,
        seconds: u64,
    ) -> Result<(), CacheServiceError> {
        let _: () = self.connection().set_ex(key, value, seconds).await?;
        Ok(())
    }

    async fn del(&self, keys: &[String]) -> Result<(), CacheServiceError> {
        let mut cmd = Cmd::new();
        cmd.arg("DEL");
        for key in keys {
            cmd.arg(key);
        }
        cmd.query_async::<_, ()>(&mut self.connection()).await?;
        Ok(())
    }

    async fn hset(&self, key: &str, field: &str, value: String) -> Result<(), CacheServiceError> {
        let _: () = self.connection().hset(key, field, value).await?;
        Ok(())
    }

    async fn hgetall(&self, key: &str) -> Result<HashMap<String, String>, CacheServiceError> {
        Ok(self.connection().hgetall(key).await?)
    }

    async fn hdel(&self, key: &str, fields: &[String]) -> Result<(), CacheServiceError> {
        let mut cmd = Cmd::new();
        cmd.arg("HDEL").arg(key);
        for field in fields {
            cmd.arg(field);
        }
        cmd.query_async::<_, ()>(&mut self.connection()).await?;
        Ok(())
    }
}

/// In-memory backend, ignores TTLs. Intended for tests.
#[derive(Default)]
pub struct MemoryBackend {
    values: Mutex<HashMap<String, Vec<u8>>>,
    hashes: Mutex<HashMap<String, HashMap<String, String>>>,
}

impl MemoryBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl CacheBackend for MemoryBackend {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, CacheServiceError> {
        Ok(self.values.lock().unwrap().get(key).cloned())
    }

    async fn mget(&self, keys: &[String]) -> Result<Vec<Option<Vec<u8>>>, CacheServiceError> {
        let values = self.values.lock().unwrap();
        Ok(keys.iter().map(|k| values.get(k).cloned()).collect())
    }

    async fn set_ex(
        &self,
        key: &str,
        value: Vec<u8>,
        _seconds: u64,
    ) -> Result<(), CacheServiceError> {
        self.values.lock().unwrap().insert(key.to_owned(), value);
        Ok(())
    }

    async fn del(&self, keys: &[String]) -> Result<(), CacheServiceError> {
        let mut values = self.values.lock().unwrap();
        keys.iter().for_each(|k| {
            values.remove(k);
        });
        Ok(())
    }

    async fn hset(&self, key: &str, field: &str, value: String) -> Result<(), CacheServiceError> {
        self.hashes
            .lock()
            .unwrap()
            .entry(key.to_owned())
            .or_default()
            .insert(field.to_owned(), value);
        Ok(())
    }

    async fn hgetall(&self, key: &str) -> Result<HashMap<String, String>, CacheServiceError> {
        Ok(self.hashes.lock().unwrap().get(key).cloned().unwrap_or_default())
    }

    async fn hdel(&self, key: &str, fields: &[String]) -> Result<(), CacheServiceError> {
        if let Some(hash) = self.hashes.lock().unwrap().get_mut(key) {
            fields.iter().for_each(|f| {
                hash.remove(f);
            });
        }
        Ok(())
    }
}
