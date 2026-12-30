use std::sync::Arc;

use stannum_domain::{ReleaseCheckInfo, ServerHiInfo};

use crate::ports::ReleaseProvider;

pub struct ReleaseService {
    provider: Arc<dyn ReleaseProvider>,
}

impl ReleaseService {
    pub fn new(provider: Arc<dyn ReleaseProvider>) -> Self {
        Self { provider }
    }

    pub fn server_hi(&self) -> ServerHiInfo {
        self.provider.server_hi()
    }

    pub fn check_update(&self, client_version: &str) -> ReleaseCheckInfo {
        self.provider.check_update(client_version)
    }
}
