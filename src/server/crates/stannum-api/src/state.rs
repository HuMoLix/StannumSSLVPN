use std::sync::Arc;

use stannum_app::AppServices;
use stannum_infra::{Database, ServerConfig};
use stannum_tunnel::init::InitReport;

#[derive(Clone)]
pub struct ApiState {
    pub config: Arc<ServerConfig>,
    pub services: Arc<AppServices>,
    pub db: Arc<Database>,
    pub init_report: Option<Arc<InitReport>>,
}
