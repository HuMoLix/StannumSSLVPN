pub mod audit_service;
pub mod auth_service;
pub mod device_service;
pub mod gateway_service;
pub mod license_service;
pub mod ports;
pub mod profile_service;
pub mod rbac_service;
pub mod release_service;
pub mod session_service;

use std::sync::Arc;

pub use audit_service::AuditService;
pub use auth_service::{AuthLoginOutcome, AuthService};
pub use device_service::DeviceService;
pub use gateway_service::GatewayService;
pub use license_service::LicenseService;
pub use ports::{
    AuditRepo, DeviceRepo, GatewayRepo, GatewayStateCache, LicenseRepo, NoopTunnelControlPort,
    PasswordHasher, RateLimiter, ReleaseProvider, RoleRepo, RuntimeMetricsSnapshot,
    ServerSettingsRepo, SessionRepo, TokenCodec, TokenStore, TotpVerifier, TunnelControlPort,
    UserRepo,
};
pub use profile_service::{ProfileLicenseRecord, ProfileService, UserProfileView};
pub use rbac_service::{EditUserCommand, RbacService, UserDetailView};
pub use release_service::ReleaseService;
pub use session_service::SessionService;

pub struct AppServices {
    pub auth: Arc<AuthService>,
    pub profile: Arc<ProfileService>,
    pub devices: Arc<DeviceService>,
    pub licenses: Arc<LicenseService>,
    pub rbac: Arc<RbacService>,
    pub gateways: Arc<GatewayService>,
    pub sessions: Arc<SessionService>,
    pub audit: Arc<AuditService>,
    pub release: Arc<ReleaseService>,
    pub rate_limiter: Arc<dyn RateLimiter>,
    pub token_store: Arc<dyn TokenStore>,
}
