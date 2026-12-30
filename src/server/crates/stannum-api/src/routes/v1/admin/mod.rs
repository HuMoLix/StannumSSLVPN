pub mod audit_logs;
pub mod devices;
pub mod gateways;
pub mod licenses;
pub mod roles;
pub mod sessions;
pub mod users;

use axum::Router;

use crate::middleware::auth::require_auth;
use crate::middleware::rbac::require_admin;
use crate::state::ApiState;

pub fn router(state: ApiState) -> Router<ApiState> {
    Router::new()
        .nest("/users", users::router())
        .nest("/licenses", licenses::router())
        .nest("/devices", devices::router())
        .nest("/gateways", gateways::router())
        .nest("/sessions", sessions::router())
        .nest("/roles", roles::router())
        .nest("/audit-logs", audit_logs::router())
        .route_layer(axum::middleware::from_fn(require_admin))
        .route_layer(axum::middleware::from_fn_with_state(state, require_auth))
}
