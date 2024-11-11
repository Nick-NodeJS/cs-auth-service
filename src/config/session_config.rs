use actix_web::cookie::{Key, SameSite};
use shared_lib::validation::validate_integer_in_range;
use dotenv::dotenv;

use super::cookie_config::{CookieConfiguration, CookieContentSecurity};

#[derive(Clone, Debug)]
pub struct SessionConfig {
    pub cookie_config: CookieConfiguration,
    pub session_ttl_sec: u64,
}

impl SessionConfig {
    pub fn new() -> Self {
        dotenv().ok();

        let session_ttl_sec = dotenv::var("SESSION_TTL_SEC")
            .expect("SESSION_TTL_SEC environment variable is not set")
            .parse()
            .expect("Invalid SESSION_TTL_SEC");

        // Session ttl in range (1 min - 30 days)
        if !validate_integer_in_range(session_ttl_sec, 60, 30 * 24 * 60 * 60) {
            panic!("Session ttl out of the range(1 min - 30 days)");
        }

        let cookie_key = dotenv::var("SESSION_COOKIE_KEY")
            .expect("Missing the SESSION_COOKIE_KEY environment variable.");

        // This param should be "None" during testing front-end locally in browser
        let same_site = match dotenv::var("SESSION_COOKIE_KEY") {
            Ok(value) => {
                match value.as_str() {
                    "None" => SameSite::None,
                    "Strict" => SameSite::Strict,
                    _ => SameSite::Lax,
                }
            }
            _ => SameSite::Lax,
        };

        Self {
            cookie_config: CookieConfiguration {
                secure: true,
                http_only: true,
                name: "id".into(),
                same_site,
                path: "/".into(),
                domain: None,
                max_age: None,
                content_security: CookieContentSecurity::Signed,
                key: Key::from(cookie_key.as_bytes()),
            },
            session_ttl_sec,
        }
    }
}
