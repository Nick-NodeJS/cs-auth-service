use aws_config::meta::region::RegionProviderChain;
use aws_config::BehaviorVersion;
use aws_sdk_sesv2::types::{Body, Content, Destination, EmailContent, Message};
use aws_sdk_sesv2::{config::Region, Client, Error};
use aws_sdk_ses::config::Credentials;

use crate::app::{providers::error::ProviderError, services::common::AsyncFn};

use super::common::{EMAIL, MOBILE};

//TODO: integrates with 3rd party to send registration emails and phone messages
pub struct NotificationProvider {
    // async_http_request: Box<dyn AsyncFn>,
}

impl NotificationProvider {
    pub fn new(_request: Box<dyn AsyncFn>) -> Self {
        NotificationProvider {
            // async_http_request: request,
        }
    }

    pub async fn send_email(&mut self, message: &str, email: EMAIL) -> Result<(), ProviderError> {
        //TODO: implement email providers
        log::debug!("Sending message {} to email {}", message, email);

        let credentials = Credentials::new(
            "your_access_key_id",
            "your_secret_access_key",
            Some("some_token".to_owned()),
        None,
            "any_provider");

        let region_provider = RegionProviderChain::first_try(Some("eu-central-1").map(Region::new))
        .or_default_provider()
        .or_else(Region::new("eu-central-1"));

        let shared_config = aws_config::defaults(BehaviorVersion::v2024_03_28())
        .region(region_provider)
        .credentials_provider(credentials)
        .load().await;
        let client = Client::new(&shared_config);

        match send_message(&client, &email, "nickb@glitchd.network", "Auth Confirmation", &message).await {
            Ok(result) => {
                dbg!(result);
            },
            Err(err) => {
                dbg!(err);
            }
        };

        Ok(())
    }

    pub fn send_mobile(&mut self, message: &str, mobile: MOBILE) -> Result<(), ProviderError> {
        //TODO: implement SMS providers
        log::debug!("Sending message {} to mobile {}", message, mobile);
        Ok(())
    }
}


// Sends a message to all members of the contact list.
async fn send_message(
    client: &Client,
    list: &str,
    from: &str,
    subject: &str,
    message: &str,
) -> Result<(), Error> {
    // Get list of email addresses from contact list.
    let resp = client
        .list_contacts()
        .contact_list_name(list)
        .send()
        .await?;

    let contacts = resp.contacts();

    let cs: Vec<String> = contacts
        .iter()
        .map(|i| i.email_address().unwrap_or_default().to_string())
        .collect();

    let mut dest: Destination = Destination::builder().build();
    dest.to_addresses = Some(cs);
    let subject_content = Content::builder()
        .data(subject)
        .charset("UTF-8")
        .build()
        .expect("building Content");
    let body_content = Content::builder()
        .data(message)
        .charset("UTF-8")
        .build()
        .expect("building Content");
    let body = Body::builder().text(body_content).build();

    let msg = Message::builder()
        .subject(subject_content)
        .body(body)
        .build();

    let email_content = EmailContent::builder().simple(msg).build();

    client
        .send_email()
        .from_email_address(from)
        .destination(dest)
        .content(email_content)
        .send()
        .await?;

    println!("Email sent to list");

    Ok(())
}
