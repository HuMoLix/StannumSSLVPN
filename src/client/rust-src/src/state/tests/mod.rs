mod auth;
mod settings;
mod tunnel;

use stannum_protocol::{AuthResponse, TunnelEngine};

use crate::models::LoginRequest;

pub(super) fn sample_login_request(remember: bool) -> LoginRequest {
    LoginRequest {
        server: "192.168.233.10:4433".to_string(),
        account: "alice".to_string(),
        password: "StrongPassword123".to_string(),
        remember_password: remember,
        auto_login: false,
        agreed_terms: true,
    }
}

pub(super) fn sample_auth_response(unlimited: bool) -> AuthResponse {
    AuthResponse {
        ok: true,
        error: None,
        server_proof: Some([0x11; 32]),
        session_id: "sess-test-1".to_string(),
        role: if unlimited {
            "管理员".to_string()
        } else {
            "普通用户".to_string()
        },
        unlimited_traffic: unlimited,
        remaining_bytes: if unlimited { 0 } else { 10 * 1024 * 1024 * 1024 },
        days_remaining: 30,
        expires_at: "2027-12-31 23:59".to_string(),
        bound_device_count: 1,
        max_device_count: 2,
        unbind_quota: 5,
        unbind_remaining: 4,
        speed_limit_mbs: None,
        tunnel: None,
        engine: TunnelEngine::Stp1,
        wg_public_key: None,
    }
}
