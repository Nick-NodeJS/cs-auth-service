//! Handler level tests of the CdkPlatform auth flow, run on in-memory fakes (no Redis/Mongo/AWS).

use actix_web::{
    http::StatusCode,
    test::{self, TestRequest},
};
use serde_json::{json, Value};

use super::fakes::{session_cookie, TestEnv};
use crate::init_test_app;

const EMAIL: &str = "user@example.com";
const PASSWORD: &str = "correct-horse";

fn register_body(email: &str) -> Value {
    json!({"email": email, "password": PASSWORD, "verify_password": PASSWORD})
}

fn login_body(email: &str, password: &str) -> Value {
    json!({"email": email, "password": password})
}

fn post(path: &str, body: &Value) -> TestRequest {
    TestRequest::post().uri(path).set_json(body)
}

/// register -> confirm by the link from the email -> returns the session cookie
macro_rules! register_and_confirm {
    ($app:expr, $env:expr, $email:expr) => {{
        let resp = test::call_service(
            &$app,
            post("/auth/cdk-platform/register", &register_body($email)).to_request(),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::OK);
        let uri = format!("/auth/cdk-platform/callback?{}", $env.notifier.last_email_query());
        let resp = test::call_service(&$app, TestRequest::get().uri(&uri).to_request()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        session_cookie(&resp).expect("confirmation must set the session cookie")
    }};
}

#[actix_rt::test]
async fn register_does_not_expose_code_by_default() {
    let env = TestEnv::new();
    let app = init_test_app!(env);

    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/register", &register_body(EMAIL)).to_request(),
    )
    .await;

    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = test::read_body_json(resp).await;
    assert_eq!(body, json!({"result": "success"}));
    assert_eq!(env.notifier.emails().len(), 1);
    assert_eq!(env.notifier.emails()[0].0, EMAIL);
}

#[actix_rt::test]
async fn register_returns_code_in_debug_mode() {
    let env = TestEnv::with_debug_mode(true);
    let app = init_test_app!(env);

    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/register", &register_body(EMAIL)).to_request(),
    )
    .await;

    let body: Value = test::read_body_json(resp).await;
    assert!(body.get("code").is_some(), "{body}");
    assert!(body.get("authorization_url").is_some(), "{body}");
}

#[actix_rt::test]
async fn register_rejects_invalid_body() {
    let env = TestEnv::new();
    let app = init_test_app!(env);
    let bodies = [
        json!({"email": "not-an-email", "password": PASSWORD, "verify_password": PASSWORD}),
        json!({"email": EMAIL, "password": PASSWORD, "verify_password": "different"}),
        json!({"email": EMAIL, "password": "short", "verify_password": "short"}),
        json!({"password": PASSWORD, "verify_password": PASSWORD}),
    ];
    for body in bodies {
        let resp = test::call_service(&app, post("/auth/cdk-platform/register", &body).to_request()).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "{body}");
    }
    assert!(env.notifier.emails().is_empty());
}

#[actix_rt::test]
async fn full_register_login_me_logout_flow() {
    let env = TestEnv::new();
    let app = init_test_app!(env);

    let cookie = register_and_confirm!(app, env, EMAIL);
    assert_eq!(env.users.users().len(), 1);

    // confirmed session is logged in
    let resp = test::call_service(
        &app,
        TestRequest::get().uri("/auth/user/me").cookie(cookie.clone()).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let me: Value = test::read_body_json(resp).await;
    assert_eq!(me["cdk_platform"]["email"], EMAIL);
    assert!(me["cdk_platform"].get("hash").is_none(), "hash must not be exposed: {me}");

    // logout, then the same user can login with the password
    let resp = test::call_service(
        &app,
        TestRequest::get().uri("/auth/logout").cookie(cookie).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);

    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/login", &login_body(EMAIL, PASSWORD)).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(session_cookie(&resp).is_some());
}

#[actix_rt::test]
async fn login_fails_with_wrong_password_and_unknown_user() {
    let env = TestEnv::new();
    let app = init_test_app!(env);
    register_and_confirm!(app, env, EMAIL);

    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/login", &login_body(EMAIL, "wrong-password")).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/login", &login_body("nobody@example.com", PASSWORD)).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[actix_rt::test]
async fn register_existing_user_is_rejected() {
    let env = TestEnv::new();
    let app = init_test_app!(env);
    register_and_confirm!(app, env, EMAIL);

    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/register", &register_body(EMAIL)).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[actix_rt::test]
async fn callback_rejects_bad_state_unknown_code_and_reuse() {
    let env = TestEnv::new();
    let app = init_test_app!(env);

    // unknown code
    let resp = test::call_service(
        &app,
        TestRequest::get()
            .uri("/auth/cdk-platform/callback?code=unknown&state=unknown")
            .to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // missing params
    let resp = test::call_service(
        &app,
        TestRequest::get().uri("/auth/cdk-platform/callback").to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // wrong state for a real code
    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/register", &register_body(EMAIL)).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let query = env.notifier.last_email_query();
    let code = query.split('&').next().unwrap().to_owned();
    let resp = test::call_service(
        &app,
        TestRequest::get()
            .uri(&format!("/auth/cdk-platform/callback?{code}&state=wrong"))
            .to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert!(env.users.users().is_empty());

    // the code is one-time: the right state can not use it after the failed attempt
    let resp = test::call_service(
        &app,
        TestRequest::get()
            .uri(&format!("/auth/cdk-platform/callback?{query}"))
            .to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[actix_rt::test]
async fn forgot_password_resets_password() {
    let env = TestEnv::new();
    let app = init_test_app!(env);
    register_and_confirm!(app, env, EMAIL);

    // unknown user
    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/forgot-password", &json!({"email": "nobody@example.com"})).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/forgot-password", &json!({"email": EMAIL})).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = test::read_body_json(resp).await;
    assert_eq!(body, json!({"result": "success"}));

    let uri = format!(
        "/auth/cdk-platform/forgot-password-callback?{}",
        env.notifier.last_email_query()
    );
    let new_password = "brand-new-password";
    let resp = test::call_service(
        &app,
        post(&uri, &json!({"password": new_password, "verify_password": new_password})).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);

    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/login", &login_body(EMAIL, PASSWORD)).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED, "old password must stop working");
    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/login", &login_body(EMAIL, new_password)).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
}

#[actix_rt::test]
async fn me_without_login_returns_no_user() {
    let env = TestEnv::new();
    let app = init_test_app!(env);

    let resp = test::call_service(&app, TestRequest::get().uri("/auth/user/me").to_request()).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[actix_rt::test]
async fn logged_in_user_can_not_login_again() {
    let env = TestEnv::new();
    let app = init_test_app!(env);
    let cookie = register_and_confirm!(app, env, EMAIL);

    let resp = test::call_service(
        &app,
        post("/auth/cdk-platform/login", &login_body(EMAIL, PASSWORD))
            .cookie(cookie)
            .to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}
