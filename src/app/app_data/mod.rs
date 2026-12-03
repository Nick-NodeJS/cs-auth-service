use std::sync::Arc;

use crate::config::{
    app_config::AppConfig, facebook_config::FacebookConfig, google_config::GoogleConfig,
    user_config::UserConfig,
};

use super::{
    app_error::AppError,
    providers::{
        cdk_platform::provider::CdkPlatformAuthProvider, facebook::provider::FacebookProvider,
        google::provider::GoogleProvider, notification::provider::NotificationProvider,
    },
    services::{
        cache::{common::CacheServiceType, service::RedisCacheService},
        common::async_http_request,
        storage::service::StorageService,
        user::service::UserService,
    },
};

#[derive(Clone)]
pub struct AppData {
    pub facebook_provider: Arc<FacebookProvider>,
    pub google_provider: Arc<GoogleProvider>,
    pub cdk_platform_auth_provider: Arc<CdkPlatformAuthProvider>,
    pub user_service: Arc<UserService>,
}

impl AppData {
    pub async fn new() -> Result<AppData, AppError> {
        // Set AppData to share services, configs etc

        // Storage service
        let storage_service = StorageService::new().await?;

        // User Cache service
        let user_cache_service = RedisCacheService::new(CacheServiceType::User).await?;

        // Session Cache service
        let session_cache_service = RedisCacheService::new(CacheServiceType::Session).await?;

        // Facebook Cache service
        let facebook_cache_service = RedisCacheService::new(CacheServiceType::Facebook).await?;

        let facebook_config = FacebookConfig::new();

        // let request = async_http_request;
        let facebook_provider = FacebookProvider::new(
            Box::new(async_http_request),
            facebook_config,
            facebook_cache_service,
        );

        // Google Cache service
        let google_cache_service = RedisCacheService::new(CacheServiceType::Google).await?;

        let google_config = GoogleConfig::new();

        // let request = async_http_request;
        let google_provider = GoogleProvider::new(
            Box::new(async_http_request),
            google_config,
            google_cache_service,
        );

        google_provider.init().await?;

        let app_config = AppConfig::new();
        // CdkPlatformAuth Cache service
        let cdk_platform_auth_cache_service =
            RedisCacheService::new(CacheServiceType::CdkPlatform).await?;

        let notification_provider = NotificationProvider::new(
            Box::new(async_http_request),
            &app_config.aws_from_address,
            &app_config.aws_access_key_id,
            &app_config.aws_secret_access_key,
            &app_config.aws_region,
        );

        let cdk_platform_auth_provider = CdkPlatformAuthProvider::new(
            app_config,
            cdk_platform_auth_cache_service,
            notification_provider,
        );

        let user_config = UserConfig::new();

        let user_service = UserService::new(
            user_config,
            storage_service,
            user_cache_service,
            session_cache_service,
        )
        .await?;

        let app_data = AppData {
            cdk_platform_auth_provider: Arc::new(cdk_platform_auth_provider),
            facebook_provider: Arc::new(facebook_provider),
            google_provider: Arc::new(google_provider),
            user_service: Arc::new(user_service),
        };
        Ok(app_data)
    }
}
