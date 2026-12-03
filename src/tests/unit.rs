//! Unit tests of pure logic and in-memory cache, no external services.

use jsonwebtoken::{decode, Algorithm, DecodingKey, Validation};

use super::fakes::TestEnv;
use crate::app::{
    models::{common::AuthProviders, session::Session, user_profile::CdkPlatformProfile},
    providers::{
        cdk_platform::{
            common::{
                check_email_and_phone, hash_password, verify_password, AccessTokenClaims,
                RefreshTokenClaims,
            },
            provider::CdkPlatformAuthProvider,
        },
        common::parse_callback_query_string,
        error::ProviderError,
    },
    services::cache::service::RedisCacheService,
};

#[test]
fn parse_callback_query_requires_code_and_state() {
    let data = parse_callback_query_string("code=abc&state=xyz").unwrap();
    assert_eq!((data.code.as_str(), data.state.as_str()), ("abc", "xyz"));

    assert!(matches!(
        parse_callback_query_string("state=xyz"),
        Err(ProviderError::CodeParamError)
    ));
    assert!(matches!(
        parse_callback_query_string("code=abc"),
        Err(ProviderError::StateParamError)
    ));
}

#[test]
fn callback_state_must_match() {
    assert!(CdkPlatformAuthProvider::validate_callback_state("a", "a").is_ok());
    assert!(matches!(
        CdkPlatformAuthProvider::validate_callback_state("a", "b"),
        Err(ProviderError::CallbackStateCacheError)
    ));
}

#[test]
fn password_hash_verifies_only_the_same_password() {
    let hash = hash_password("secret-password").unwrap();
    assert_ne!(hash, "secret-password");
    assert!(verify_password("secret-password", &hash).is_ok());
    assert!(verify_password("other-password", &hash).is_err());
}

#[test]
fn credentials_need_email_or_phone() {
    assert!(check_email_and_phone(&None, &None).is_err());
    assert!(check_email_and_phone(&Some("a@b.c".into()), &None).is_ok());
    assert!(check_email_and_phone(&None, &Some("+1234567890".into())).is_ok());
}

#[test]
fn tokens_carry_user_identity_and_expire() {
    let env = TestEnv::new();
    let profile = CdkPlatformProfile {
        user_id: bson::oid::ObjectId::new(),
        name: "name".into(),
        email: Some("user@example.com".into()),
        email_verified: false,
        phone: None,
        phone_verified: false,
        picture: None,
        hash: "hash".into(),
    };

    let tokens = env.app_data.cdk_platform_auth_provider.get_tokens(&profile).unwrap();

    let key = DecodingKey::from_secret(b"test-secret");
    let validation = Validation::new(Algorithm::HS256);
    let access = tokens.access_token.unwrap();
    let claims = decode::<AccessTokenClaims>(&access.token_string, &key, &validation)
        .unwrap()
        .claims;
    assert_eq!(claims.sub, profile.user_id.to_string());
    assert_eq!(claims.aud, "test-app");
    assert_eq!(claims.email, profile.email);

    let refresh = tokens.refresh_token.unwrap();
    let refresh_claims = decode::<RefreshTokenClaims>(&refresh.token_string, &key, &validation)
        .unwrap()
        .claims;
    assert_eq!(refresh_claims.sub, profile.user_id.to_string());
    assert!(refresh_claims.exp > claims.exp, "refresh token must outlive access token");

    // token signed with another secret is rejected
    let wrong_key = DecodingKey::from_secret(b"another-secret");
    assert!(decode::<AccessTokenClaims>(&access.token_string, &wrong_key, &validation).is_err());
}

#[actix_rt::test]
async fn in_memory_cache_stores_values_and_sets() {
    let cache = RedisCacheService::in_memory();
    let session = Session::get_anonymous_session(None);

    assert!(cache.get_value::<Session>("missing").await.unwrap().is_none());

    cache.set_value_with_ttl("k", &session, 10).await.unwrap();
    let stored = cache.get_value::<Session>("k").await.unwrap().unwrap();
    assert_eq!(stored.id, session.id);

    let many = cache
        .get_values::<Session>(vec!["k".into(), "missing".into()])
        .await
        .unwrap();
    assert!(many[0].is_some() && many[1].is_none());

    cache.set("set", ("a", "1".into())).await.unwrap();
    cache.set("set", ("b", "2".into())).await.unwrap();
    assert_eq!(cache.get_all_set_values("set").await.unwrap().len(), 2);
    cache.delete_set_values("set", vec!["a".into()]).await.unwrap();
    assert_eq!(cache.get_all_set_values("set").await.unwrap().len(), 1);

    cache.delete_values(vec!["k".into()]).await.unwrap();
    assert!(cache.get_value::<Session>("k").await.unwrap().is_none());
}

#[test]
fn anonymous_session_is_anonymous() {
    let session = Session::get_anonymous_session(None);
    assert!(session.is_anonymous());
    assert!(matches!(session.auth_provider, AuthProviders::CdkPlatform));
}
