use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginPrefs {
    pub saved_server: String,
    pub saved_account: String,
    #[serde(default)]
    pub saved_password: String,
    pub remember_password: bool,
    pub auto_login: bool,
    pub agreed_terms: bool,
    pub server_history: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    pub server: String,
    pub account: String,
    pub password: String,
    pub remember_password: bool,
    pub auto_login: bool,
    pub agreed_terms: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
    pub server: String,
    pub account: String,
    #[serde(default)]
    pub password: String,
    pub activation_code: String,
    pub agreed_terms: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
    pub confirm_password: String,
}
