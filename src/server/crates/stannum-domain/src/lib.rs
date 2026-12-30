pub mod audit;
pub mod auth;
pub mod device;
pub mod error;
pub mod gateway;
pub mod license;
pub mod rbac;
pub mod release;
pub mod session;
pub mod types;

pub use audit::AuditLogEntry;
pub use auth::{TokenClaims, TokenKind, TokenPair, User, UserStatus};
pub use device::DeviceBinding;
pub use error::{DomainError, DomainResult};
pub use gateway::{GatewayMetrics, GatewayNode, GatewayStatus};
pub use license::{GenerateLicensesSpec, License, LicenseStatus};
pub use rbac::{
    default_roles, is_admin_role, is_unlimited_role, is_valid_role, role_unbind_quota,
    validate_user_role_edit, RoleInfo, MAX_ADMIN_COUNT, ROLE_ADMIN, ROLE_BANNED, ROLE_SUPER_ADMIN,
    ROLE_USER, ROLE_VIP,
};
pub use release::{ReleaseCheckInfo, ServerHiInfo};
pub use session::{SessionRecord, SessionStatus};
pub use types::{
    format_clock_label, format_datetime_now, format_expiry_after_days, mask_license_key,
    now_unix_secs, PageQuery, PageResult, DEFAULT_NEW_USER_QUOTA_BYTES, GIB,
};
