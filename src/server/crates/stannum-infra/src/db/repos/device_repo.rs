use std::sync::Arc;

use async_trait::async_trait;
use stannum_app::DeviceRepo;
use stannum_domain::{DeviceBinding, DomainError, DomainResult};

use crate::db::Database;

pub struct JsonDeviceRepo(pub Arc<Database>);

#[async_trait]
impl DeviceRepo for JsonDeviceRepo {
    async fn list_by_user(&self, username: &str) -> DomainResult<Vec<DeviceBinding>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard
            .devices
            .iter()
            .filter(|d| d.username == username)
            .cloned()
            .collect())
    }

    async fn list_all(&self) -> DomainResult<Vec<DeviceBinding>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard.devices.clone())
    }

    async fn upsert(&self, binding: DeviceBinding) -> DomainResult<()> {
        {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            if let Some(slot) = guard
                .devices
                .iter_mut()
                .find(|d| d.username == binding.username && d.machine_id == binding.machine_id)
            {
                *slot = binding;
            } else {
                guard.devices.push(binding);
            }
        }
        self.0.persist();
        Ok(())
    }

    async fn unbind_user_devices(&self, username: &str) -> DomainResult<usize> {
        let count = {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            let mut updated = 0usize;
            for dev in guard.devices.iter_mut().filter(|d| d.username == username && d.bound) {
                dev.bound = false;
                updated += 1;
            }
            updated
        };
        self.0.persist();
        Ok(count)
    }
}
