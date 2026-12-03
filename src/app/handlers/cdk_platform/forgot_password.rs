use crate::app::{
    app_data::AppData,
    app_error::AppError,
    handlers::common::response::{SUCCESS, USER_WITH_THE_CREDENTIALS_DOES_NOT_EXISTS},
    models::session::Session,
    providers::cdk_platform::common::ForgotPasswordQueryData,
    services::common::{error_as_json, result_as_json},
};
use actix_web::{web, HttpResponse};
use actix_web_validator::Json;
use serde_json::json;

/// return CdkPlatform Auth URL as json
pub async fn forgot_password(
    app_data: web::Data<AppData>,
    query_data: Json<ForgotPasswordQueryData>,
    session: Session,
) -> Result<HttpResponse, AppError> {
    //TODO: check if it possible validate on request query parsing step
    query_data.validate()?;

    // Check if user with the credentials exists
    let user_service = app_data.user_service.lock()?;
    if user_service
        .find_user_by_credentials(&query_data.to_credentials())
        .await?
        .is_none()
    {
        return Ok(HttpResponse::BadRequest().json(error_as_json(USER_WITH_THE_CREDENTIALS_DOES_NOT_EXISTS)));
    }
    // Generate the authorization URL and params to verify it in next
    let mut cdk_platform_auth_provider = app_data.cdk_platform_auth_provider.lock()?;

    let (auth_url, code) =
        cdk_platform_auth_provider.get_forgot_password_callback_url(&query_data, session).await?;

    // Return code on forgot password request in debug mode only
    if cdk_platform_auth_provider.is_debug_mode() {
        return Ok(HttpResponse::Ok().json(json!({"authorization_url": auth_url, "code": code})));
    }
    Ok(HttpResponse::Ok().json(result_as_json(SUCCESS)))
}
