use std::sync::Arc;

use async_trait::async_trait;
use stannum_app::LicenseRepo;
use stannum_domain::{DomainError, DomainResult, License};

use crate::db::Database;

pub struct JsonLicenseRepo(pub Arc<Database>);

#[async_trait]
impl LicenseRepo for JsonLicenseRepo {
    async fn find_by_code(&self, code: &str) -> DomainResult<Option<License>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard
            .licenses
            .iter()
            .find(|l| l.code.eq_ignore_ascii_case(code))
            .cloned())
    }

    async fn list_all(&self) -> DomainResult<Vec<License>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard.licenses.clone())
    }

    async fn list_by_user(&self, username: &str) -> DomainResult<Vec<License>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard
            .licenses
            .iter()
            .filter(|l| l.used_by.as_deref() == Some(username))
            .cloned()
            .collect())
    }

    async fn insert_front(&self, license: License) -> DomainResult<()> {
        {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            guard.licenses.insert(0, license);
        }
        self.0.persist();
        Ok(())
    }

    async fn update(&self, license: License) -> DomainResult<()> {
        {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            if let Some(slot) = guard
                .licenses
                .iter_mut()
                .find(|l| l.code.eq_ignore_ascii_case(&license.code))
            {
                *slot = license;
            }
        }
        self.0.persist();
        Ok(())
    }

    async fn delete_by_code(&self, code: &str) -> DomainResult<bool> {
        let removed = {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            let before = guard.licenses.len();
            guard.licenses.retain(|l| !l.code.eq_ignore_ascii_case(code));
            before != guard.licenses.len()
        };
        if removed {
            self.0.persist();
        }
        Ok(removed)
    }
}
