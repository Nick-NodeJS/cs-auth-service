use async_trait::async_trait;
use bson::oid::ObjectId;
use bson::Document;
use chrono::Utc;
use mongodb::bson::{self, doc};
use mongodb::Collection;

use crate::app::models::{user::User, user_profile::UserProfile};
use crate::app::services::cache::service::RedisCacheService;
use crate::app::services::storage::service::StorageService;
use crate::config::user_config::UserConfig;

use super::error::UserRepositoryError;

#[derive(Debug)]
pub struct UserRepository {
    config: UserConfig,
    collection: String,
    cache: RedisCacheService,
    storage: StorageService,
}

/// User persistence used by services; MongoDB + Redis cache in production, in-memory in tests
#[async_trait]
pub trait UserStore: std::fmt::Debug + Send + Sync {
    async fn find_user_by_id(&self, user_id: &ObjectId) -> Result<Option<User>, UserRepositoryError>;
    async fn find_user_by_email(&self, email: &str) -> Result<Option<User>, UserRepositoryError>;
    async fn find_user_by_phone(&self, phone: &str) -> Result<Option<User>, UserRepositoryError>;
    async fn find_user_by_profile(
        &self,
        profile: UserProfile,
    ) -> Result<Option<User>, UserRepositoryError>;
    async fn insert_user(&self, user: &User) -> Result<(), UserRepositoryError>;
    async fn delete_by_id(&self, user_id: &ObjectId) -> Result<(), UserRepositoryError>;
    async fn update_user_with_profile(
        &self,
        user_id: &ObjectId,
        user_profile: UserProfile,
    ) -> Result<User, UserRepositoryError>;
    async fn update_user_with_hash(
        &self,
        user_id: &ObjectId,
        hash: String,
    ) -> Result<User, UserRepositoryError>;
}

#[async_trait]
impl UserStore for UserRepository {
    async fn find_user_by_id(&self, user_id: &ObjectId) -> Result<Option<User>, UserRepositoryError> {
        UserRepository::find_user_by_id(self, user_id).await
    }
    async fn find_user_by_email(&self, email: &str) -> Result<Option<User>, UserRepositoryError> {
        UserRepository::find_user_by_email(self, email).await
    }
    async fn find_user_by_phone(&self, phone: &str) -> Result<Option<User>, UserRepositoryError> {
        UserRepository::find_user_by_phone(self, phone).await
    }
    async fn find_user_by_profile(
        &self,
        profile: UserProfile,
    ) -> Result<Option<User>, UserRepositoryError> {
        UserRepository::find_user_by_profile(self, profile).await
    }
    async fn insert_user(&self, user: &User) -> Result<(), UserRepositoryError> {
        UserRepository::insert_user(self, user).await
    }
    async fn delete_by_id(&self, user_id: &ObjectId) -> Result<(), UserRepositoryError> {
        UserRepository::delete_by_id(self, user_id).await
    }
    async fn update_user_with_profile(
        &self,
        user_id: &ObjectId,
        user_profile: UserProfile,
    ) -> Result<User, UserRepositoryError> {
        UserRepository::update_user_with_profile(self, user_id, user_profile).await
    }
    async fn update_user_with_hash(
        &self,
        user_id: &ObjectId,
        hash: String,
    ) -> Result<User, UserRepositoryError> {
        UserRepository::update_user_with_hash(self, user_id, hash).await
    }
}

//#[allow(unused)]
impl UserRepository {
    pub fn new(cache: RedisCacheService, config: UserConfig, storage: StorageService) -> Self {
        UserRepository {
            config,
            collection: storage.config.user_collection.clone(),
            cache,
            storage,
        }
    }

    pub async fn find_user_by_id(
        &self,
        user_id: &ObjectId,
    ) -> Result<Option<User>, UserRepositoryError> {
        if let Some(user) = self.get_user_by_id_from_cache(user_id).await? {
            return Ok(Some(user));
        };
        let user_from_storage = self.get_user_by_id_from_storage(user_id).await?;
        if let Some(user) = user_from_storage.clone() {
            self.set_user_in_cache(&user).await?;
        }
        Ok(user_from_storage)
    }

    // Update it to have extra option to filter by provider
    pub async fn find_user_by_email(
        &self,
        email: &str,
    ) -> Result<Option<User>, UserRepositoryError> {
        let filter = get_find_user_by_email_query(email);
        self.find_one(filter).await
    }

    pub async fn find_user_by_phone(
        &self,
        email: &str,
    ) -> Result<Option<User>, UserRepositoryError> {
        let filter = get_find_user_by_phone_query(email);
        self.find_one(filter).await
    }

    pub async fn find_user_by_profile(
        &self,
        profile: UserProfile,
    ) -> Result<Option<User>, UserRepositoryError> {
        let filter = get_find_user_by_profile_query(profile);
        let user = self.find_one(filter).await?;
        Ok(user)
    }

    pub async fn find_one(&self, filter: Document) -> Result<Option<User>, UserRepositoryError> {
        let user = self.get_collection().find_one(filter, None).await?;
        Ok(user)
    }

    pub async fn update_user(
        &self,
        user_id: &ObjectId,
        data_to_update: Document,
    ) -> Result<User, UserRepositoryError> {
        let user = self.update_user_in_storage(user_id, data_to_update).await?;
        self.set_user_in_cache(&user).await?;
        Ok(user)
    }

    pub async fn insert_user(&self, user: &User) -> Result<(), UserRepositoryError> {
        self.insert_user_in_storage(user).await?;
        self.set_user_in_cache(user).await?;
        Ok(())
    }

    pub async fn delete_by_id(&self, user_id: &ObjectId) -> Result<(), UserRepositoryError> {
        self.delete_by_id_in_storage(user_id).await?;
        self.delete_by_id_in_cache(user_id).await?;
        Ok(())
    }

    pub async fn update_user_with_profile(
        &self,
        user_id: &ObjectId,
        user_profile: UserProfile,
    ) -> Result<User, UserRepositoryError> {
        let query = get_update_user_profile_query(user_profile);
        let user = self.update_user(user_id, query).await?;
        Ok(user)
    }

    pub async fn update_user_with_hash(
        &self,
        user_id: &ObjectId,
        hash: String,
    ) -> Result<User, UserRepositoryError> {
        let query = get_update_user_hash(hash);
        let user = self.update_user(user_id, query).await?;
        Ok(user)
    }

    fn get_collection(&self) -> Collection<User> {
        self.storage.get_collection::<User>(&self.collection)
    }

    async fn get_user_by_id_from_cache(
        &self,
        user_id: &ObjectId,
    ) -> Result<Option<User>, UserRepositoryError> {
        let try_user = self
            .cache
            .get_value::<User>(&User::get_user_cache_key(user_id.to_string().as_ref()))
            .await;
        let user = match try_user {
            Ok(user_string) => user_string,
            Err(err) => {
                println!("ERROR: {}", err);
                return Ok(None);
            }
        };
        Ok(user)
    }

    async fn set_user_in_cache(&self, user: &User) -> Result<(), UserRepositoryError> {
        self.cache.set_data_with_ttl::<User>(
            &User::get_user_cache_key(user.id.to_string().as_ref()),
            user.to_owned(),
            self.config.user_cache_ttl_sec,
        ).await?;
        Ok(())
    }

    async fn delete_by_id_in_cache(
        &self,
        user_id: &ObjectId,
    ) -> Result<(), UserRepositoryError> {
        let key = User::get_user_cache_key(user_id.to_string().as_ref());
        self.cache.delete_values(vec![key]).await?;
        Ok(())
    }

    async fn insert_user_in_storage(&self, user: &User) -> Result<(), UserRepositoryError> {
        self.get_collection().insert_one(user, None).await?;
        Ok(())
    }

    async fn update_user_in_storage(
        &self,
        user_id: &ObjectId,
        data_to_update: Document,
    ) -> Result<User, UserRepositoryError> {
        let filter = get_find_user_by_id_query(user_id);
        if let Some(user) = self
            .get_collection()
            .find_one_and_update(
                filter.clone(),
                doc! { "$set": data_to_update.clone() },
                None,
            )
            .await?
        {
            Ok(user)
        } else {
            log::error!(
                "Error to update user. filter: {}, data: {}",
                filter,
                data_to_update
            );
            Err(UserRepositoryError::UpdateUserError)
        }
    }

    async fn get_user_by_id_from_storage(
        &self,
        user_id: &ObjectId,
    ) -> Result<Option<User>, UserRepositoryError> {
        let filter = get_find_user_by_id_query(user_id);
        let user = self.get_collection().find_one(filter, None).await?;
        Ok(user)
    }

    async fn delete_by_id_in_storage(&self, user_id: &ObjectId) -> Result<(), UserRepositoryError> {
        self.get_collection()
            .delete_one(get_find_user_by_id_query(user_id), None)
            .await?;
        Ok(())
    }
}

fn get_update_user_hash(hash: String) -> Document {
    doc! {
        "cdk_platform.hash": hash,
    }
}

fn get_update_user_profile_query(user_profile: UserProfile) -> Document {
    let mut data_to_update = match user_profile {
        UserProfile::CdkPlatform(cdk_platform_profile) => {
            doc! {
                "cdk_platform.name": cdk_platform_profile.name,
                "cdk_platform.email": cdk_platform_profile.email,
                "cdk_platform.email_verified": cdk_platform_profile.email_verified,
                "cdk_platform.picture": cdk_platform_profile.picture,
            }
        }
        UserProfile::Google(google_profile) => {
            doc! {
                "google.name": google_profile.name,
                "google.email": google_profile.email,
                "google.email_verified": google_profile.email_verified,
                "google.picture": google_profile.picture,
            }
        }
        UserProfile::Facebook(facebook_profile) => {
            doc! {
                "facebook.name": facebook_profile.name,
                "facebook.email": facebook_profile.email,
            }
        }
    };
    data_to_update.insert("updated_at", Utc::now());

    data_to_update
}

fn get_find_user_by_profile_query(user_profile: UserProfile) -> Document {
    let mut query = doc! {};
    match user_profile {
        UserProfile::CdkPlatform(cdk_platform_profile) => {
            query.insert("cdk_platform.user_id", cdk_platform_profile.user_id);
        }
        UserProfile::Google(google_profile) => {
            query.insert("google.user_id", google_profile.user_id);
        }
        UserProfile::Facebook(facebook_profile) => {
            query.insert("facebook.user_id", facebook_profile.user_id);
        }
    }

    query
}

fn get_find_user_by_id_query(user_id: &ObjectId) -> Document {
    doc! {
        "_id": user_id
    }
}

fn get_find_user_by_email_query(email: &str) -> Document {
    doc! {
        "$or": [
            doc! {
                "cdk_platform.email": email
            },
            doc! {
                "google.email": email
            },
            doc! {
                "facebook.email": email
            }
        ]
    }
}

fn get_find_user_by_phone_query(phone: &str) -> Document {
    doc! {
        "cdk_platform.phone": phone
    }
}
