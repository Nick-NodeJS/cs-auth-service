use mongodb::bson::ser::Error as MongoDBBsonError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageServiceError {
    #[error("MongoDB error")]
    MongoDBError(#[from] mongodb::error::Error),

    #[error("MongoDBBsonError error")]
    MongoDBBsonError(#[from] MongoDBBsonError),

    #[error("MongoDBBsonDeError error")]
    MongoDBBsonDeError(#[from] mongodb::bson::de::Error),
}
