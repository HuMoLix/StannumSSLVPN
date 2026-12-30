use stannum_app::AppServices;
use stannum_domain::{format_datetime_now, UserStatus, ROLE_BANNED};
use tracing::info;

pub async fn run(services: &AppServices) {
    let Ok(users) = services.rbac.list_users().await else {
        return;
    };
    let low_or_empty = users
        .iter()
        .filter(|u| !u.unlimited && u.role != ROLE_BANNED && u.status == UserStatus::Active && u.remaining_bytes == 0)
        .count();
    if low_or_empty > 0 {
        info!(checked_at = %format_datetime_now(), low_or_empty, "quota check completed");
    }
}
