use stannum_app::AppServices;
use tracing::info;

pub async fn run(services: &AppServices) {
    let archived = services.audit.archive_excess(200).await.unwrap_or(0);
    if archived > 0 {
        info!(archived, "archived excess audit log entries");
    }
}
