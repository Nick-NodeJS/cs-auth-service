use std::string::FromUtf8Error;

use actix_web::http::header::InvalidHeaderValue;
use awc::error::{JsonPayloadError, SendRequestError};
use jsonwebtoken::errors::Error as JWTError;
use oauth2::RequestTokenError;
use thiserror::Error;

use crate::app::services::cache::error::CacheServiceError;

use super::{
    cdk_platform::error::CdkPlatformAuthProviderError, facebook::error::FacebookProviderError,
    google::error::GoogleProviderError,
};

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("{0}")]
    CdkPlatformAuthProviderError(#[from] CdkPlatformAuthProviderError),

    #[error("{0}")]
    FacebookProviderError(#[from] FacebookProviderError),

    #[error("{0}")]
    GoogleProviderError(#[from] GoogleProviderError),

    #[error("{0}")]
    CacheServiceError(#[from] CacheServiceError),

    #[error("JWT decoding error")]
    JWTDecodingError(#[from] JWTError),

    #[error("Send request error")]
    SendRequestError(#[from] SendRequestError),

    #[error("Json payload error")]
    JsonPayloadError(#[from] JsonPayloadError),

    #[error("Error")]
    Error(String),

    #[error("No callback state in cache error")]
    CallbackStateCacheError,

    #[error("Token data response error")]
    TokenDataResponseError,

    #[error("OAuth2 request token error")]
    OAuth2RequestTokenError,

    #[error("Invalid query string error")]
    QueryStringError,

    #[error("Invalid code paramater error")]
    CodeParamError,

    #[error("Invalid state paramater error")]
    StateParamError,

    #[error("Error to parse Url string")]
    UrlParseError(#[from] oauth2::url::ParseError),

    #[error("Serde json error")]
    SerdeJsonError(#[from] serde_json::Error),

    #[error("FromUtf8Error")]
    FromUtf8Error(#[from] FromUtf8Error),

    #[error("Wrong token, unable to get header error")]
    BadTokenStructure,

    #[error("Base64 decode error")]
    Base64DecodeError(#[from] base64::DecodeError),

    #[error("HeaderToStr error")]
    HeaderToStrError(#[from] actix_web::http::header::ToStrError),

    #[error("chrono::Parse error")]
    ChronoParseError(#[from] chrono::ParseError),

    #[error("InvalidHeaderValue error")]
    InvalidHeaderValue(#[from] InvalidHeaderValue),
}

impl From<String> for ProviderError {
    fn from(err: String) -> Self {
        ProviderError::Error(err)
    }
}

impl<T, P> From<RequestTokenError<T, P>> for ProviderError
where
    T: std::error::Error,
    P: oauth2::ErrorResponse,
{
    fn from(err: RequestTokenError<T, P>) -> Self {
        log::warn!("OAuth2 request token error: {:?}", err);
        ProviderError::OAuth2RequestTokenError
    }
}
