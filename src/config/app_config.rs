use dotenv::dotenv;
use serde::Deserialize;
use shared_lib::validation::{is_valid_ipv4, validate_ip_port};

#[derive(Deserialize, Clone)]
pub struct AppConfig {
    pub app_id: String,
    pub auth_callback_url: String,
    pub forgot_password_callback_url: String,
    pub cache_state_ttl_sec: u64,
    pub server_address: String,
    pub server_port: u16,
    pub jwt_access_token_ttl_sec: i64,
    pub jwt_refresh_token_ttl_sec: i64,
    pub jwt_secret: String,
    pub aws_from_address: String,
    pub aws_access_key_id: String,
    pub aws_secret_access_key: String,
    pub aws_region: String,
    pub debug_mode: bool,
}

impl AppConfig {
    pub fn new() -> Self {
        dotenv().ok();

        let app_id = dotenv::var("APP_ID").expect("APP_ID environment variable is not set");

        let server_address =
            dotenv::var("SERVER_ADDRESS").expect("SERVER_ADDRESS environment variable is not set");

        // Validate and parse the server port
        let server_port = dotenv::var("SERVER_PORT")
            .expect("SERVER_PORT environment variable is not set")
            .parse()
            .expect("Invalid server port");

        if !validate_ip_port(server_port) {
            panic!("Server port out of the range");
        }

        // Validate server address using the ip-address crate
        if !is_valid_ipv4(&server_address) {
            panic!("Invalid server address");
        }

        let auth_callback_url = dotenv::var("AUTH_CALLBACK_URL")
            .expect("Missing the AUTH_CALLBACK_URL environment variable.");

        let forgot_password_callback_url = dotenv::var("FORGOT_PASSWORD_CALLBACK_URL")
            .expect("Missing the FORGOT_PASSWORD_CALLBACK_URL environment variable.");

        let jwt_access_token_ttl_sec = dotenv::var("ACCESS_TOKEN_TTL_SEC")
            .expect("ACCESS_TOKEN_TTL_SEC environment variable is not set")
            .parse()
            .expect("Invalid ACCESS_TOKEN_TTL_SEC");

        let jwt_refresh_token_ttl_sec = dotenv::var("REFRESH_TOKEN_TTL_SEC")
            .expect("REFRESH_TOKEN_TTL_SEC environment variable is not set")
            .parse()
            .expect("Invalid REFRESH_TOKEN_TTL_SEC");

        let jwt_secret =
            dotenv::var("JWT_SECRET").expect("JWT_SECRET environment variable is not set");

        let cache_state_ttl_sec: u64 = dotenv::var("CACHE_STATE_TTL_SEC")
            .expect("CACHE_STATE_TTL_SEC environment variable is not set")
            .parse()
            .expect("Invalid CACHE_STATE_TTL_SEC");

        let aws_from_address = dotenv::var("AWS_FROM_ADDRESS")
            .expect("AWS_FROM_ADDRESS environment variable is not set");
        let aws_access_key_id = dotenv::var("AWS_ACCESS_KEY_ID")
            .expect("AWS_ACCESS_KEY_ID environment variable is not set");
        let aws_secret_access_key = dotenv::var("AWS_SECRET_ACCESS_KEY")
            .expect("AWS_SECRET_ACCESS_KEY environment variable is not set");
        let aws_region =
            dotenv::var("AWS_REGION").expect("AWS_REGION environment variable is not set");
        let debug_mode = dotenv::var("DEBUG_MODE")
            .map(|v| matches!(v.to_lowercase().as_str(), "true" | "1"))
            .unwrap_or(false);
        Self {
            app_id,
            auth_callback_url,
            forgot_password_callback_url,
            cache_state_ttl_sec,
            jwt_access_token_ttl_sec,
            jwt_refresh_token_ttl_sec,
            jwt_secret,
            server_address,
            server_port,
            aws_from_address,
            aws_access_key_id,
            aws_secret_access_key,
            aws_region,
            debug_mode,
            // Add other configuration settings here
        }
    }

    // Combine server address and port as a single string
    pub fn server_address_with_port(&self) -> String {
        format!("{}:{}", self.server_address, self.server_port)
    }
}
