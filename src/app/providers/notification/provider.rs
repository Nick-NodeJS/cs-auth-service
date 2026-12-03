use async_trait::async_trait;
use aws_config::meta::region::RegionProviderChain;
use aws_config::BehaviorVersion;
use aws_sdk_ses::config::Credentials;
use aws_sdk_sesv2::types::{Content, Destination, EmailContent, Message};
use aws_sdk_sesv2::{config::Region, Client, Error};

use crate::app::{providers::error::ProviderError, services::common::AsyncFn};

use super::common::{Notifier, EMAIL, MOBILE};

//TODO: integrates with 3rd party to send registration emails and phone messages
pub struct NotificationProvider {
    // async_http_request: Box<dyn AsyncFn>,
    aws_from_address: String,
    aws_credentials: Credentials,
    aws_region: String,
}

impl NotificationProvider {
    pub fn new(
        _request: Box<dyn AsyncFn>,
        aws_from_address: &str,
        aws_access_key_id: &str,
        aws_secret_access_key: &str,
        aws_region: &str,
    ) -> Self {
        NotificationProvider {
            // async_http_request: request,
            aws_from_address: aws_from_address.to_owned(),
            aws_credentials: Credentials::new(
                aws_access_key_id,
                aws_secret_access_key,
                None,
                None,
                "AWS_SES",
            ),
            aws_region: aws_region.to_owned(),
        }
    }
}

#[async_trait]
impl Notifier for NotificationProvider {
    async fn send_email(&self, message: &str, email: EMAIL) -> Result<(), ProviderError> {
        log::debug!("Sending message {} to email {}", message, email);

        let region_provider =
            RegionProviderChain::first_try(Some(self.aws_region.clone()).map(Region::new))
                .or_default_provider()
                .or_else(Region::new("eu-central-1"));

        let shared_config = aws_config::defaults(BehaviorVersion::v2024_03_28())
            .region(region_provider)
            .credentials_provider(self.aws_credentials.clone())
            .load()
            .await;
        let client = Client::new(&shared_config);
        dbg!(message);
        dbg!(email.clone());
        match send_message(
            &client,
            &email,
            &self.aws_from_address,
            "Auth Confirmation",
            &message,
        )
        .await
        {
            Ok(result) => {
                dbg!(result);
            }
            Err(err) => {
                dbg!(err);
            }
        };

        Ok(())
    }

    async fn send_mobile(&self, message: &str, mobile: MOBILE) -> Result<(), ProviderError> {
        //TODO: implement SMS providers
        log::debug!("Sending message {} to mobile {}", message, mobile);
        Ok(())
    }
}

// Sends a message to from.
async fn send_message(
    client: &Client,
    to: &str,
    from: &str,
    subject: &str,
    message: &str,
) -> Result<(), Error> {
    let destination = Destination::builder().to_addresses(to).build();

    let subject_content = Content::builder().data(subject).build()?;

    let body_content = Content::builder().data(message).build()?;

    let message = Message::builder()
        .subject(subject_content)
        .body(
            aws_sdk_sesv2::types::Body::builder()
                .text(body_content)
                .build(),
        )
        .build();

    let email_content = EmailContent::builder().simple(message).build();

    let result = client
        .send_email()
        .from_email_address(from)
        .destination(destination)
        .content(email_content)
        .send()
        .await?;

    log::debug!("Email sent successfully: {:?}", result);
    Ok(())
}
