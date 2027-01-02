pub mod admin;
pub mod auth;
pub mod devices;
pub mod gateways;
pub mod profile;
pub mod sessions;
pub mod updates;

use axum::Router;

use crate::middleware::auth::require_auth;
use crate::middleware::timestamp::require_api_security_layer;
use crate::state::ApiState;

pub fn router(state: ApiState) -> Router<ApiState> {
    let authed_user = Router::new()
        .nest("/profile", profile::router())
        .nest("/devices", devices::router())
        .nest("/sessions", sessions::router())
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            require_auth,
        ));

    Router::new()
        .nest("/auth", auth::router(state.clone()))
        .nest("/gateways", gateways::router())
        .nest("/updates", updates::router())
        .merge(authed_user)
        .nest("/admin", admin::router(state.clone()))
        .route_layer(axum::middleware::from_fn_with_state(
            state,
            require_api_security_layer,
        ))
}
