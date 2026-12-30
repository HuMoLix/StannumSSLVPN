mod admin;
mod auth;
mod settings;
mod tunnel;

use crate::models::LoginRequest;

use super::{MOCK_DEFAULT_ACCOUNT, MOCK_DEFAULT_PASSWORD, MOCK_SERVER_ADDRESS};

pub(super) fn valid_login() -> LoginRequest {
    LoginRequest {
        server: MOCK_SERVER_ADDRESS.to_string(),
        account: MOCK_DEFAULT_ACCOUNT.to_string(),
        password: MOCK_DEFAULT_PASSWORD.to_string(),
        remember_password: true,
        auto_login: false,
        agreed_terms: true,
    }
}

pub(super) fn login_request(account: &str, password: &str) -> LoginRequest {
    LoginRequest {
        server: MOCK_SERVER_ADDRESS.to_string(),
        account: account.to_string(),
        password: password.to_string(),
        remember_password: false,
        auto_login: false,
        agreed_terms: true,
    }
}
