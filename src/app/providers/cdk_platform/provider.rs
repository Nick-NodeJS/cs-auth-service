use std::sync::Arc;

use base64::Engine;
use chrono::{Duration, Utc};
use oauth2::PkceCodeChallenge;
use redis::FromRedisValue;
use serde::Serialize;
use url::Url;

use crate::{
    app::{
        models::{
            session::Session, session_tokens::SessionTokens, token::Token,
            user_profile::CdkPlatformProfile,
        },
        providers::{error::ProviderError, notification::common::Notifier},
        services::cache::service::RedisCacheService,
        shared::jwt::encode_claims,
    },
    config::app_config::AppConfig,
};

use super::{
    common::{
        hash_password, AccessTokenClaims, CallbackCacheData, Credentials, ForgotPasswordQueryData,
        RefreshTokenClaims, RegisterQueryData,
    },
    error::CdkPlatformAuthProviderError,
};

/// Cache key of a pending request for the email; flows must not share it
fn email_cache_key(flow: &str, email: &str) -> String {
    format!("{}::{}", flow, base64::prelude::BASE64_STANDARD.encode(email))
}

pub struct CdkPlatformAuthProvider {
    cache_service: RedisCacheService,
    config: AppConfig,
    notification_provider: Arc<dyn Notifier>,
}

impl CdkPlatformAuthProvider {
    pub fn new(
        config: AppConfig,
        cache_service: RedisCacheService,
        notification_provider: Arc<dyn Notifier>,
    ) -> Self {
        CdkPlatformAuthProvider {
            cache_service,
            config,
            notification_provider,
        }
    }

    pub fn is_debug_mode(&self) -> bool {
        self.config.debug_mode
    }

    pub async fn get_forgot_password_callback_url(
        &self,
        forgot_password_query_data: &ForgotPasswordQueryData,
        session: Session,
    ) -> Result<(String, String), ProviderError> {
        if let Some(email) = &forgot_password_query_data.email {
            let email_cache_key = email_cache_key("forgot-password", email);
            if let Some(cache_data) = self
                .cache_service
                .get_value::<CallbackCacheData>(&email_cache_key)
                .await?
            {
                return Ok((cache_data.callback_url, "na".to_owned()));
            };
        }

        // Create a PKCE code verifier and SHA-256 encode it as a code challenge.
        let (pkce_code_challenge, pkce_code_verifier) = PkceCodeChallenge::new_random_sha256();
        let code = &pkce_code_challenge.as_str().to_string();
        let callback_url = Url::parse_with_params(
            self.config.auth_callback_url.as_ref(),
            &[("state", pkce_code_verifier.secret().to_string())],
        )?;
        // set auth data to cache
        let callback_cache_data = CallbackCacheData {
            pkce_code_verifier: pkce_code_verifier.secret().to_string(),
            session,
            email: forgot_password_query_data.email.clone(),
            phone: forgot_password_query_data.phone.clone(),
            hash: None,
            callback_url: callback_url.to_string(),
        };
        self.set_data_to_cache(code, &callback_cache_data).await?;

        self.send_code(
            code.clone().as_ref(),
            pkce_code_verifier.secret().to_string().as_ref(),
            &forgot_password_query_data.to_credentials(),
            &callback_url,
        )
        .await?;

        if let Some(email) = &forgot_password_query_data.email {
            let email_cache_key = email_cache_key("forgot-password", email);
            self.set_data_to_cache(&email_cache_key, &callback_cache_data).await?;
        }

        Ok((callback_url.to_string(), code.to_string()))
    }

    pub async fn get_callback_url(
        &self,
        register_query_data: &RegisterQueryData,
        session: Session,
    ) -> Result<(String, String), ProviderError> {
        if let Some(email) = &register_query_data.email {
            let email_cache_key = email_cache_key("register", email);
            if let Some(cache_data) = self
                .cache_service
                .get_value::<CallbackCacheData>(&email_cache_key)
                .await?
            {
                return Ok((cache_data.callback_url, "na".to_owned()));
            };
        }

        // Create a PKCE code verifier and SHA-256 encode it as a code challenge.
        let (pkce_code_challenge, pkce_code_verifier) = PkceCodeChallenge::new_random_sha256();
        let code = &pkce_code_challenge.as_str().to_string();
        let auth_url = Url::parse_with_params(
            self.config.auth_callback_url.as_ref(),
            &[("state", pkce_code_verifier.secret().to_string())],
        )?;
        // set auth data to cache
        let callback_cache_data = CallbackCacheData {
            pkce_code_verifier: pkce_code_verifier.secret().to_string(),
            session,
            //TODO: investigate how to optimize pwd hashing to decrease operation time
            hash: Some(
                hash_password(register_query_data.password.as_str()).map_err(|_| {
                    ProviderError::CdkPlatformAuthProviderError(
                        CdkPlatformAuthProviderError::Argon2PassHashError,
                    )
                })?,
            ),
            email: register_query_data.email.clone(),
            phone: register_query_data.phone.clone(),
            callback_url: auth_url.to_string(),
        };

        self.set_data_to_cache(code, &callback_cache_data).await?;

        self.send_code(
            code.clone().as_ref(),
            pkce_code_verifier.secret().to_string().as_ref(),
            &register_query_data.to_credentials(),
            &auth_url,
        )
        .await?;

        if let Some(email) = &register_query_data.email {
            let email_cache_key = email_cache_key("register", email);
            self.set_data_to_cache(&email_cache_key, &callback_cache_data).await?;
        }

        Ok((auth_url.to_string(), code.to_string()))
    }

    pub async fn set_data_to_cache<T>(&self, key: &str, data: &T) -> Result<(), ProviderError>
    where
        T: Serialize + Sync,
    {
        self.cache_service
            .set_value_with_ttl(key, data, self.config.cache_state_ttl_sec)
            .await?;
        Ok(())
    }

    pub async fn send_code(
        &self,
        code: &str,
        state: &str,
        data: &Credentials,
        callback_url: &Url,
    ) -> Result<(), ProviderError> {
        if let Some(email) = data.email.to_owned() {
            //TODO: implement auth email to send not only code
            let mut url = callback_url.clone();
            url.set_query(Some(format!("code={}&state={}", code, state).as_ref()));
            let message = url.to_string();
            self.notification_provider
                .send_email(&message, email)
                .await?;
        } else {
            let mobile =
                data.phone
                    .to_owned()
                    .ok_or(ProviderError::CdkPlatformAuthProviderError(
                        CdkPlatformAuthProviderError::BadLoginQueryData,
                    ))?;
            //TODO: implement auth message to send not only code
            self.notification_provider.send_mobile(code, mobile).await?;
        }
        Ok(())
    }

    pub async fn get_cache_data_by_code<T>(&self, code: &str) -> Result<T, ProviderError>
    where
        T: FromRedisValue + std::fmt::Debug,
    {
        let data = self.cache_service.get_value::<T>(code).await?;
        log::debug!("{:?}", &data);
        if let Some(register_data) = data {
            // delete cache register data to avoid using it again
            self.cache_service.delete_values(vec![code.to_string()]).await?;
            return Ok(register_data);
        }
        Err(ProviderError::CallbackStateCacheError)
    }

    pub fn get_tokens(
        &self,
        user_profile: &CdkPlatformProfile,
    ) -> Result<SessionTokens, ProviderError> {
        let config = self.config.clone();
        let profile = user_profile.clone();
        let access_token_expiration =
            Utc::now() + Duration::seconds(self.config.jwt_access_token_ttl_sec);
        let access_token_claims = AccessTokenClaims {
            aud: config.app_id.clone(),
            sub: profile.user_id.to_string(),
            email: profile.email,
            email_verified: user_profile.email_verified,
            phone: profile.phone,
            phone_verified: user_profile.phone_verified,
            name: profile.name,
            exp: access_token_expiration.timestamp(),
        };
        let access_token_string = encode_claims::<AccessTokenClaims>(
            &access_token_claims,
            &self.config.jwt_secret,
            None,
        )?;

        let refresh_token_expiration =
            Utc::now() + Duration::seconds(self.config.jwt_refresh_token_ttl_sec);
        let refresh_token_claims = RefreshTokenClaims {
            aud: config.app_id,
            sub: user_profile.user_id.to_string(),
            exp: refresh_token_expiration.timestamp(),
        };
        let refresh_token_string = encode_claims::<RefreshTokenClaims>(
            &refresh_token_claims,
            &self.config.jwt_secret,
            None,
        )?;
        let tokens = SessionTokens {
            access_token: Some(Token {
                token_string: access_token_string,
                expire: Some(access_token_expiration),
            }),
            refresh_token: Some(Token {
                token_string: refresh_token_string,
                expire: Some(refresh_token_expiration),
            }),
            extra_token: None,
        };
        Ok(tokens)
    }

    pub fn create_user_profile(
        &self,
        user_data: &CallbackCacheData,
    ) -> Result<CdkPlatformProfile, ProviderError> {
        let hash = match user_data.hash.clone() {
            Some(password_hash) => password_hash,
            None => return Err(ProviderError::CallbackStateCacheError),
        };
        let user_profile = CdkPlatformProfile {
            user_id: user_data.session.user_id,
            name: String::from(""),
            email: user_data.email.clone(),
            email_verified: false,
            phone: user_data.phone.clone(),
            phone_verified: false,
            picture: None,
            hash,
        };
        Ok(user_profile)
    }

    pub fn validate_callback_state(
        cache_state: &str,
        callback_state: &str,
    ) -> Result<(), ProviderError> {
        if cache_state == callback_state {
            return Ok(());
        }
        log::debug!(
            "Callback state {} doesnt equal to cache state {}",
            callback_state,
            cache_state
        );
        Err(ProviderError::CallbackStateCacheError)
    }
}
