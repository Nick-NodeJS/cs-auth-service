use async_trait::async_trait;

use crate::app::providers::error::ProviderError;

pub type EMAIL = String;
pub type MOBILE = String;

/// Sends auth messages (email, sms) to a user
#[async_trait]
pub trait Notifier: Send + Sync {
    async fn send_email(&self, message: &str, email: EMAIL) -> Result<(), ProviderError>;
    async fn send_mobile(&self, message: &str, mobile: MOBILE) -> Result<(), ProviderError>;
}
