use actix_web::{
    web::{self},
    HttpRequest, HttpResponse,
};
use actix_web_validator::Json;

use crate::app::{
    app_data::AppData,
    app_error::AppError,
    handlers::common::response::{NO_USER_FOUND, SUCCESS, USER_SHOULD_RELOGIN},
    models::{session::Session, user_profile::UserProfile},
    providers::{
        cdk_platform::{common::{hash_password, Credentials, ForgotPasswordCacheData, ForgotPasswordCallbackQueryData}, error::CdkPlatformAuthProviderError, provider::CdkPlatformAuthProvider}, common::parse_callback_query_string, error::ProviderError
    },
    services::common::{error_as_json, result_as_json},
};

pub async fn forgot_password_callback(
    req: HttpRequest,
    app_data: web::Data<AppData>,
    forgot_password_data: Json<ForgotPasswordCallbackQueryData>,
    session: Session,
) -> Result<HttpResponse, AppError> {
    let callback_query_data = parse_callback_query_string(req.query_string())?;

    let mut user_service = app_data.user_service.lock()?;
    let mut cdk_platform_auth_provider = app_data.cdk_platform_auth_provider.lock()?;
    log::debug!("{:?}", &callback_query_data.code);
    // Check if state the same it sent on login step
    let forgot_password_cache_data =
        cdk_platform_auth_provider.get_cache_data_by_code::<ForgotPasswordCacheData>(&callback_query_data.code)?;

    CdkPlatformAuthProvider::validate_callback_state(
        &forgot_password_cache_data.pkce_code_verifier,
        &callback_query_data.state,
    )?;
    //TODO:
    // - implement uniq key on user storage or other logic to avoid email or phone duplicates

    let credentials = Credentials {
        email: forgot_password_cache_data.email.clone(),
        phone: forgot_password_cache_data.phone.clone(),
    };
    let mut user = match user_service.find_user_by_credentials(&credentials).await? {
        Some(user) => user,
        None => return Ok(HttpResponse::Unauthorized().json(error_as_json(NO_USER_FOUND)))
    };

    let new_hash = hash_password(forgot_password_data.password.as_str()).map_err(|_| {
        ProviderError::CdkPlatformAuthProviderError(
            CdkPlatformAuthProviderError::Argon2PassHashError,
        )
    })?;

    user = user_service.update_user_hash(&user.id, new_hash).await?;

    let user_profile = match user.cdk_platform {
        Some(profile) => profile,
        // TODO: modify the response
        None => return Ok(HttpResponse::Unauthorized().json(error_as_json(USER_SHOULD_RELOGIN)))
    };

    let tokens = cdk_platform_auth_provider.get_tokens(&user_profile)?;

    if let Some(user_session) = user_service
        .get_user_session(
            tokens,
            UserProfile::CdkPlatform(user_profile.clone()),
            forgot_password_cache_data.session.metadata.clone(),
        )
        .await?
    {
        log::debug!(
            "User {} loged in with CdkPlatform successfuly",
            &user_session.user_id
        );
        let mut response = HttpResponse::Ok().json(result_as_json(SUCCESS));
        user_service.set_session_cookie(response.head_mut(), &user_session)?;
        user_service
            .remove_anonymous_sessions(vec![forgot_password_cache_data.session, session])
            .await?;

        Ok(response)
    } else {
        //TODO: check if this logic is required
        log::warn!(
            "\nCdkPlatform user_id: {} has no data in system. Should relogin to CdkPlatform\n",
            user_profile.user_id
        );
        // TODO: investigate if it's better for UX to pass throw login to return auth_url on this step
        Ok(HttpResponse::Unauthorized().json(error_as_json(USER_SHOULD_RELOGIN)))
    }
}
