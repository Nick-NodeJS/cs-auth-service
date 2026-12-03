//! In-memory fakes and a ready-to-use test environment for service and handler tests.

use std::sync::{Arc, Mutex};

use actix_web::cookie::{Cookie, Key, SameSite};
use async_trait::async_trait;
use bson::oid::ObjectId;
use oauth2::{HttpRequest, HttpResponse};

use crate::app::{
    app_data::AppData,
    models::{
        user::User,
        user_profile::UserProfile,
    },
    providers::{
        cdk_platform::provider::CdkPlatformAuthProvider,
        error::ProviderError,
        facebook::provider::FacebookProvider,
        google::provider::GoogleProvider,
        notification::common::{Notifier, EMAIL, MOBILE},
    },
    repositories::user::{error::UserRepositoryError, repository::UserStore},
    services::{
        cache::service::RedisCacheService, session::service::SessionService,
        user::service::UserService,
    },
};
use crate::config::{
    app_config::AppConfig,
    cookie_config::{CookieConfiguration, CookieContentSecurity},
    facebook_config::FacebookConfig,
    google_config::GoogleConfig,
    session_config::SessionConfig,
};

#[derive(Debug, Default)]
pub struct MemoryUserStore {
    users: Mutex<Vec<User>>,
}

impl MemoryUserStore {
    pub fn users(&self) -> Vec<User> {
        self.users.lock().unwrap().clone()
    }

    fn update<F: FnOnce(&mut User)>(
        &self,
        user_id: &ObjectId,
        update: F,
    ) -> Result<User, UserRepositoryError> {
        let mut users = self.users.lock().unwrap();
        let user = users
            .iter_mut()
            .find(|u| &u.id == user_id)
            .ok_or(UserRepositoryError::UpdateUserError)?;
        update(user);
        user.updated_at = chrono::Utc::now();
        Ok(user.clone())
    }
}

#[async_trait]
impl UserStore for MemoryUserStore {
    async fn find_user_by_id(&self, user_id: &ObjectId) -> Result<Option<User>, UserRepositoryError> {
        Ok(self.users().into_iter().find(|u| &u.id == user_id))
    }

    async fn find_user_by_email(&self, email: &str) -> Result<Option<User>, UserRepositoryError> {
        let is_email = |e: &Option<String>| e.as_deref() == Some(email);
        Ok(self.users().into_iter().find(|u| {
            u.cdk_platform.as_ref().map_or(false, |p| is_email(&p.email))
                || u.google.as_ref().map_or(false, |p| p.email == email)
                || u.facebook.as_ref().map_or(false, |p| is_email(&p.email))
        }))
    }

    async fn find_user_by_phone(&self, phone: &str) -> Result<Option<User>, UserRepositoryError> {
        Ok(self.users().into_iter().find(|u| {
            u.cdk_platform
                .as_ref()
                .map_or(false, |p| p.phone.as_deref() == Some(phone))
        }))
    }

    async fn find_user_by_profile(
        &self,
        profile: UserProfile,
    ) -> Result<Option<User>, UserRepositoryError> {
        Ok(self.users().into_iter().find(|u| match &profile {
            UserProfile::CdkPlatform(p) => u.cdk_platform.as_ref().map_or(false, |x| x.user_id == p.user_id),
            UserProfile::Google(p) => u.google.as_ref().map_or(false, |x| x.user_id == p.user_id),
            UserProfile::Facebook(p) => u.facebook.as_ref().map_or(false, |x| x.user_id == p.user_id),
        }))
    }

    async fn insert_user(&self, user: &User) -> Result<(), UserRepositoryError> {
        self.users.lock().unwrap().push(user.clone());
        Ok(())
    }

    async fn delete_by_id(&self, user_id: &ObjectId) -> Result<(), UserRepositoryError> {
        self.users.lock().unwrap().retain(|u| &u.id != user_id);
        Ok(())
    }

    async fn update_user_with_profile(
        &self,
        user_id: &ObjectId,
        user_profile: UserProfile,
    ) -> Result<User, UserRepositoryError> {
        self.update(user_id, |user| match user_profile {
            UserProfile::CdkPlatform(p) => {
                if let Some(x) = user.cdk_platform.as_mut() {
                    x.name = p.name;
                    x.email = p.email;
                    x.email_verified = p.email_verified;
                    x.picture = p.picture;
                }
            }
            UserProfile::Google(p) => {
                if let Some(x) = user.google.as_mut() {
                    x.name = p.name;
                    x.email = p.email;
                    x.email_verified = p.email_verified;
                    x.picture = p.picture;
                }
            }
            UserProfile::Facebook(p) => {
                if let Some(x) = user.facebook.as_mut() {
                    x.name = p.name;
                    x.email = p.email;
                }
            }
        })
    }

    async fn update_user_with_hash(
        &self,
        user_id: &ObjectId,
        hash: String,
    ) -> Result<User, UserRepositoryError> {
        self.update(user_id, |user| {
            if let Some(profile) = user.cdk_platform.as_mut() {
                profile.hash = hash;
            }
        })
    }
}

/// Collects every message the service tries to send
#[derive(Debug, Default)]
pub struct RecordingNotifier {
    emails: Mutex<Vec<(String, String)>>,
    mobiles: Mutex<Vec<(String, String)>>,
}

impl RecordingNotifier {
    /// (recipient, message) pairs
    pub fn emails(&self) -> Vec<(String, String)> {
        self.emails.lock().unwrap().clone()
    }

    pub fn mobiles(&self) -> Vec<(String, String)> {
        self.mobiles.lock().unwrap().clone()
    }

    /// query string (`code=..&state=..`) of the last sent email link
    pub fn last_email_query(&self) -> String {
        let (_, message) = self.emails().pop().expect("no email was sent");
        url::Url::parse(&message)
            .expect("email message must be an url")
            .query()
            .expect("email url must have a query")
            .to_owned()
    }
}

#[async_trait]
impl Notifier for RecordingNotifier {
    async fn send_email(&self, message: &str, email: EMAIL) -> Result<(), ProviderError> {
        self.emails.lock().unwrap().push((email, message.to_owned()));
        Ok(())
    }

    async fn send_mobile(&self, message: &str, mobile: MOBILE) -> Result<(), ProviderError> {
        self.mobiles.lock().unwrap().push((mobile, message.to_owned()));
        Ok(())
    }
}

async fn no_http(_: HttpRequest) -> Result<HttpResponse, oauth2::reqwest::AsyncHttpClientError> {
    Err(oauth2::reqwest::Error::Other("no http in tests".into()))
}

pub struct TestEnv {
    pub app_data: AppData,
    pub notifier: Arc<RecordingNotifier>,
    pub users: Arc<MemoryUserStore>,
    pub session_cache: RedisCacheService,
    pub session_config: SessionConfig,
}

pub fn app_config(debug_mode: bool) -> AppConfig {
    AppConfig {
        app_id: "test-app".into(),
        auth_callback_url: "http://localhost/auth/cdk-platform/callback".into(),
        forgot_password_callback_url: "http://localhost/forgot-password".into(),
        cache_state_ttl_sec: 60,
        server_address: "127.0.0.1".into(),
        server_port: 8080,
        jwt_access_token_ttl_sec: 300,
        jwt_refresh_token_ttl_sec: 3600,
        jwt_secret: "test-secret".into(),
        aws_from_address: "from@test".into(),
        aws_access_key_id: "key".into(),
        aws_secret_access_key: "secret".into(),
        aws_region: "eu-central-1".into(),
        debug_mode,
    }
}

pub fn session_config() -> SessionConfig {
    SessionConfig {
        cookie_config: CookieConfiguration {
            secure: false,
            http_only: true,
            name: "id".into(),
            same_site: SameSite::Lax,
            path: "/".into(),
            domain: None,
            max_age: None,
            content_security: CookieContentSecurity::Signed,
            key: Key::generate(),
        },
        session_ttl_sec: 3600,
    }
}

impl TestEnv {
    pub fn new() -> Self {
        Self::with_debug_mode(false)
    }

    pub fn with_debug_mode(debug_mode: bool) -> Self {
        let notifier = Arc::new(RecordingNotifier::default());
        let users = Arc::new(MemoryUserStore::default());
        let session_cache = RedisCacheService::in_memory();
        let session_config = session_config();

        let cdk_platform_auth_provider = CdkPlatformAuthProvider::new(
            app_config(debug_mode),
            RedisCacheService::in_memory(),
            notifier.clone(),
        );
        let google_provider = GoogleProvider::new(
            Box::new(no_http),
            GoogleConfig {
                google_client_id: "id".into(),
                google_client_secret: "secret".into(),
                google_oauth_url: "http://localhost/oauth".into(),
                google_token_url: "http://localhost/token".into(),
                google_revoke_url: "http://localhost/revoke".into(),
                google_redirect_url: "http://localhost/redirect".into(),
                google_userinfo_url: "http://localhost/userinfo".into(),
                google_cert_url: "http://localhost/certs".into(),
                google_cache_state_ttl_sec: 60,
                google_cache_certs_key: "certs".into(),
            },
            RedisCacheService::in_memory(),
        );
        let facebook_provider = FacebookProvider::new(
            Box::new(no_http),
            FacebookConfig {
                facebook_client_id: "id".into(),
                facebook_client_secret: "secret".into(),
                facebook_oauth_url: "http://localhost/oauth".into(),
                facebook_token_url: "http://localhost/token".into(),
                facebook_revoke_url: "http://localhost/revoke".into(),
                facebook_redirect_url: "http://localhost/redirect".into(),
                facebook_graph_url: "http://localhost/graph".into(),
                facebook_cache_state_ttl_sec: 60,
                facebook_debug_token_url: "http://localhost/debug".into(),
            },
            RedisCacheService::in_memory(),
        );
        let session_service = SessionService::new(session_config.clone(), session_cache.clone());
        let user_service = UserService::new(users.clone(), session_service);

        TestEnv {
            app_data: AppData {
                facebook_provider: Arc::new(facebook_provider),
                google_provider: Arc::new(google_provider),
                cdk_platform_auth_provider: Arc::new(cdk_platform_auth_provider),
                user_service: Arc::new(user_service),
            },
            notifier,
            users,
            session_cache,
            session_config,
        }
    }
}

/// Session cookie set by a response, to send it back on the next request
pub fn session_cookie<B>(response: &actix_web::dev::ServiceResponse<B>) -> Option<Cookie<'static>> {
    response
        .response()
        .cookies()
        .find(|c| c.name() == "id")
        .map(|c| c.into_owned())
}

/// Builds a full test service: session middleware + auth routes + error handler
#[macro_export]
macro_rules! init_test_app {
    ($env:expr) => {{
        actix_web::test::init_service(
            actix_web::App::new()
                .app_data(actix_web::web::Data::new($env.app_data.clone()))
                .app_data(
                    actix_web_validator::JsonConfig::default()
                        .error_handler($crate::app::app_error::error_handler),
                )
                .service(
                    actix_web::web::scope($crate::app::common::api_path::AUTH)
                        .wrap($crate::app::middlewares::session::SessionMiddleware::new(
                            $env.session_cache.clone(),
                            $env.session_config.clone(),
                        ))
                        .configure($crate::app::configure_routes),
                ),
        )
        .await
    }};
}
