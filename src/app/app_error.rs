use actix_web::{error, http::{header::ContentType, StatusCode}, Error, HttpRequest, HttpResponse};
use log::error;
use thiserror::Error;
use validator::ValidationError;

use super::{
    providers::{cdk_platform::error::CdkPlatformAuthProviderError, error::ProviderError},
    services::{
        cache::error::CacheServiceError, common::error_as_json,
        storage::error::StorageServiceError, user::error::UserServiceError,
    },
};

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    ProviderError(#[from] ProviderError),

    #[error("{0}")]
    UserServiceError(#[from] UserServiceError),

    #[error("{0}")]
    StorageServiceError(#[from] StorageServiceError),

    #[error("{0}")]
    CacheServiceError(#[from] CacheServiceError),

    #[error("{0}")]
    ValidationError(#[from] ValidationError),
}

impl error::ResponseError for AppError {
    fn status_code(&self) -> StatusCode {
        match self {
            AppError::ValidationError(_) => StatusCode::BAD_REQUEST,
            AppError::ProviderError(err) => match err {
                ProviderError::CallbackStateCacheError
                | ProviderError::QueryStringError
                | ProviderError::CodeParamError
                | ProviderError::StateParamError
                | ProviderError::CdkPlatformAuthProviderError(
                    CdkPlatformAuthProviderError::BadLoginQueryData,
                ) => StatusCode::BAD_REQUEST,
                ProviderError::JWTDecodingError(_) | ProviderError::BadTokenStructure => {
                    StatusCode::UNAUTHORIZED
                }
                ProviderError::SendRequestError(_)
                | ProviderError::OAuth2RequestTokenError
                | ProviderError::TokenDataResponseError
                | ProviderError::GoogleProviderError(_)
                | ProviderError::FacebookProviderError(_) => StatusCode::BAD_GATEWAY,
                ProviderError::CacheServiceError(_) => StatusCode::SERVICE_UNAVAILABLE,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            },
            AppError::CacheServiceError(_) | AppError::StorageServiceError(_) => {
                StatusCode::SERVICE_UNAVAILABLE
            }
            AppError::UserServiceError(err) if err.is_unavailable() => {
                StatusCode::SERVICE_UNAVAILABLE
            }
            AppError::UserServiceError(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn error_response(&self) -> HttpResponse {
        let status = self.status_code();
        // do not expose internal details of server-side errors to a client
        let message = if status.is_server_error() {
            error!("{} {}: {:?}", status.as_u16(), self, self);
            status.canonical_reason().unwrap_or("Internal error").to_owned()
        } else {
            log::debug!("{} {}", status.as_u16(), self);
            self.to_string()
        };
        HttpResponse::build(status)
            .insert_header(ContentType::json())
            .json(error_as_json(&message))
    }
}

//FromResidual<Result<Infallible, Box<dyn StdError>>>

//TODO: implement default error handler

pub fn error_handler(err: actix_web_validator::Error, _: &HttpRequest) -> Error {
    let bs = format!("{}", &err);
    // Validation error response as json
    let response = HttpResponse::BadRequest().json(error_as_json(bs.as_ref()));
    error::InternalError::from_response(err, response).into()
}

#[cfg(test)]
mod tests {
    use actix_web::{body::to_bytes, http::StatusCode, ResponseError};

    use super::*;

    #[test]
    fn maps_error_to_status() {
        let cases = [
            (AppError::from(ProviderError::CodeParamError), StatusCode::BAD_REQUEST),
            (AppError::from(ProviderError::CallbackStateCacheError), StatusCode::BAD_REQUEST),
            (AppError::from(ProviderError::JWTDecodingError(jsonwebtoken::errors::ErrorKind::InvalidToken.into())), StatusCode::UNAUTHORIZED),
            (AppError::from(ProviderError::SendRequestError(awc::error::SendRequestError::Timeout)), StatusCode::BAD_GATEWAY),
            (AppError::from(ValidationError::new("bad")), StatusCode::BAD_REQUEST),
            (AppError::from(CacheServiceError::SerdeJsonError(serde_json::from_str::<u8>("x").unwrap_err())), StatusCode::SERVICE_UNAVAILABLE),
            (AppError::from(ProviderError::Error(String::new())), StatusCode::INTERNAL_SERVER_ERROR),
        ];
        for (err, status) in cases {
            assert_eq!(err.status_code(), status, "{:?}", err);
        }
    }

    #[actix_rt::test]
    async fn hides_server_error_details() {
        let body = to_bytes(AppError::from(CacheServiceError::SerdeJsonError(serde_json::from_str::<u8>("x").unwrap_err())).error_response().into_body())
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&body);
        assert!(!text.contains("SerdeJson"), "{}", text);
    }
}
