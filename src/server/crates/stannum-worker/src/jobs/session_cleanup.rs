use stannum_app::AppServices;
use stannum_domain::now_unix_secs;
use tracing::info;

pub async fn run(services: &AppServices) {
    let cleaned_sessions = services.sessions.cleanup_stale(300).await.unwrap_or(0);
    let pruned_tokens = services
        .token_store
        .prune_expired(now_unix_secs())
        .await
        .unwrap_or(0);
    if cleaned_sessions > 0 || pruned_tokens > 0 {
        info!(cleaned_sessions, pruned_tokens, "session & token cleanup finished");
    }
}
