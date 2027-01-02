use std::sync::Arc;

use async_trait::async_trait;
use stannum_app::ServerSettingsRepo;
use stannum_domain::DomainResult;

use crate::db::Database;

pub struct SqliteServerSettingsRepo(pub Arc<Database>);

#[async_trait]
impl ServerSettingsRepo for SqliteServerSettingsRepo {
    async fn get(&self, key: &str) -> DomainResult<Option<String>> {
        self.0.get_setting(key)
    }

    async fn set(&self, key: &str, value: &str) -> DomainResult<()> {
        self.0.set_setting(key, value)
    }
}
