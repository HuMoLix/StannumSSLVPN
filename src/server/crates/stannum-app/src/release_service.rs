use std::sync::Arc;

use stannum_domain::{ClientVersionContext, ReleaseCheckInfo, ServerHiInfo};

use crate::ports::ReleaseProvider;

pub struct ReleaseService {
    provider: Arc<dyn ReleaseProvider>,
}

impl ReleaseService {
    pub fn new(provider: Arc<dyn ReleaseProvider>) -> Self {
        Self { provider }
    }

    pub fn server_hi(&self, ctx: &ClientVersionContext) -> ServerHiInfo {
        self.provider.server_hi(ctx)
    }

    pub fn check_update(&self, ctx: &ClientVersionContext) -> ReleaseCheckInfo {
        self.provider.check_update(ctx)
    }
}
