use thiserror::Error;

#[derive(Debug, Error)]
pub enum CdkPlatformAuthProviderError {
    #[error("Argon2 Password Hash error")]
    Argon2PassHashError,

    #[error("Error: Bad Login Query Data, must have `email` or `mobile`")]
    BadLoginQueryData,
}

impl From<argon2::password_hash::Error> for CdkPlatformAuthProviderError {
    fn from(err: argon2::password_hash::Error) -> Self {
        log::debug!("SendRequestError: {:?}", err);
        return CdkPlatformAuthProviderError::Argon2PassHashError;
    }
}
