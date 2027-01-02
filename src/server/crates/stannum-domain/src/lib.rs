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

pub use audit::{
    AuditLogEntry, BehaviorAuditClientSummary, BehaviorAuditRecord, BehaviorAuditResponse,
};
pub use auth::{TokenClaims, TokenKind, TokenPair, User, UserStatus};
pub use device::{DeviceBinding, UserDeviceRecord};
pub use error::{DomainError, DomainResult};
pub use gateway::{
    ClientTrafficShare, GatewayMetrics, GatewayNode, GatewayStatus, TrafficAnalytics, TrafficPoint,
};
pub use license::{GenerateLicensesSpec, License, LicenseStatus};
pub use rbac::{
    default_roles, effective_speed_limit_mbs, is_admin_role, is_unlimited_role, is_valid_role,
    role_default_speed_mbs, role_max_devices, role_max_devices_dto, role_unbind_quota,
    validate_user_role_edit, RoleInfo, MAX_ADMIN_COUNT, ROLE_ADMIN, ROLE_BANNED, ROLE_SUPER_ADMIN,
    ROLE_USER, ROLE_VIP,
};
pub use release::{ClientVersionContext, ReleaseCheckInfo, ServerHiInfo};
pub use session::{SessionRecord, SessionStatus};
pub use types::{
    format_clock_label, format_datetime_from_unix_secs, format_datetime_now,
    format_expiry_after_days, is_infinite_duration, is_infinite_traffic, mask_license_key,
    now_unix_secs, PageQuery, PageResult, DEFAULT_NEW_USER_QUOTA_BYTES, GIB,
    INFINITE_DURATION_THRESHOLD_DAYS, INFINITE_TRAFFIC_THRESHOLD_BYTES,
    LICENSE_UNLIMITED_TRAFFIC_BYTES, PIB, SUPER_ADMIN_TRAFFIC_BYTES, TIB, UNLIMITED_DURATION_DAYS,
};
