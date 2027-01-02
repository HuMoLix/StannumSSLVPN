use stannum_domain::{role_default_speed_mbs, TokenPair, User};
pub use stannum_protocol::{
    ChangePasswordBody, LoginBody, LoginResponseDto, LogoutBody, RefreshBody, RegisterBody,
    UserSummaryDto,
};

pub fn user_summary_from(u: &User) -> UserSummaryDto {
    UserSummaryDto {
        username: u.username.clone(),
        role: u.role.clone(),
        unlimited: u.unlimited,
        remaining_bytes: u.remaining_bytes,
        days_remaining: u.days_remaining,
        expires_at: u.expires_at.clone(),
        speed_limit_mbs: u.effective_speed_mbs(),
        speed_limit_override_mbs: u.speed_limit_override_mbs,
        role_default_speed_mbs: role_default_speed_mbs(&u.role),
        bound_device_count: u.bound_device_count,
        max_device_count: u.max_device_count,
        unbind_quota: u.unbind_quota,
        unbind_remaining: u.unbind_remaining,
    }
}

pub fn login_response_from(tokens: TokenPair, user: &User) -> LoginResponseDto {
    LoginResponseDto {
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        expires_in_secs: tokens.expires_in_secs,
        user: user_summary_from(user),
    }
}
