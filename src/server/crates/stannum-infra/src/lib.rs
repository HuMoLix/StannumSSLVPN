pub mod cache;
pub mod config;
pub mod crypto;
pub mod db;
pub mod release;
pub mod telemetry;

use std::sync::Arc;

use stannum_app::{
    AppServices, AuditService, AuthService, DeviceService, GatewayService, LicenseService,
    ProfileService, RbacService, ReleaseService, SessionService, TunnelControlPort,
};

pub use config::{SeedUserConfig, ServerConfig};
pub use db::{BootstrapAdminNotice, Database};

pub struct InfraRuntime {
    pub config: ServerConfig,
    pub db: Arc<Database>,
    pub services: Arc<AppServices>,
}

impl InfraRuntime {
    pub fn build(config: ServerConfig, tunnel: Arc<dyn TunnelControlPort>) -> Self {
        let db = Arc::new(Database::new(&config));
        let user_repo = Arc::new(db::repos::SqliteUserRepo(db.clone()));
        let role_repo = Arc::new(db::repos::SqliteRoleRepo(db.clone()));
        let license_repo = Arc::new(db::repos::SqliteLicenseRepo(db.clone()));
        let device_repo = Arc::new(db::repos::SqliteDeviceRepo(db.clone()));
        let gateway_repo = Arc::new(db::repos::SqliteGatewayRepo(db.clone()));
        let session_repo = Arc::new(db::repos::SqliteSessionRepo(db.clone()));
        let settings_repo = Arc::new(db::repos::SqliteServerSettingsRepo(db.clone()));
        let audit_repo = Arc::new(db::repos::SqliteAuditRepo(db.clone()));

        let token_store = Arc::new(cache::SqliteTokenStore(db.clone()));
        let rate_limiter = Arc::new(cache::SlidingWindowRateLimiter::new(config.rate_limit_rpm));
        let gw_cache = Arc::new(cache::MemoryGatewayStateCache::new(
            config.listen_addr.to_string(),
            config.server_version.clone(),
        ));

        let hasher = Arc::new(crypto::StannumPasswordHasher);
        let tokens = Arc::new(crypto::HmacTokenCodec::new(
            config.jwt_secret.clone().into_bytes(),
            config.access_token_ttl_secs,
            config.refresh_token_ttl_secs,
        ));
        let totp = Arc::new(crypto::Rfc6238TotpVerifier);
        let release_provider = Arc::new(release::ConfigReleaseProvider::from_config(&config));

        let audit = Arc::new(AuditService::new(audit_repo));
        let auth = Arc::new(AuthService::new(
            user_repo.clone(),
            license_repo.clone(),
            device_repo.clone(),
            token_store.clone(),
            hasher.clone(),
            tokens,
            totp,
            audit.clone(),
        ));
        let profile = Arc::new(ProfileService::new(user_repo.clone(), license_repo.clone()));
        let devices = Arc::new(DeviceService::new(
            user_repo.clone(),
            device_repo.clone(),
            tunnel.clone(),
            audit.clone(),
        ));
        let licenses = Arc::new(LicenseService::new(
            license_repo.clone(),
            user_repo.clone(),
            tunnel.clone(),
            audit.clone(),
        ));
        let rbac = Arc::new(RbacService::new(
            user_repo.clone(),
            role_repo,
            license_repo,
            device_repo,
            hasher,
            tunnel.clone(),
            audit.clone(),
        ));
        let gateways = Arc::new(GatewayService::new(
            gateway_repo,
            gw_cache,
            tunnel.clone(),
            settings_repo,
            audit.clone(),
            config.server_version.clone(),
        ));
        let sessions = Arc::new(SessionService::new(
            session_repo,
            user_repo,
            tunnel,
            audit.clone(),
        ));
        let release = Arc::new(ReleaseService::new(release_provider));

        let services = Arc::new(AppServices {
            auth,
            profile,
            devices,
            licenses,
            rbac,
            gateways,
            sessions,
            audit,
            release,
            rate_limiter,
            token_store,
        });

        Self {
            config,
            db,
            services,
        }
    }
}
