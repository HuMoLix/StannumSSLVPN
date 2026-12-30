use stannum_app::AppServices;
use tracing::debug;

pub async fn run(services: &AppServices) {
    if let Ok(checked) = services.gateways.refresh_health().await {
        debug!(checked, "gateway health refresh completed");
    }
}
