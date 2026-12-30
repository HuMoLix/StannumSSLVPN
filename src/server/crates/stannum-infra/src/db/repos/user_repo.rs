use std::sync::Arc;

use async_trait::async_trait;
use stannum_app::UserRepo;
use stannum_domain::{DomainError, DomainResult, User};

use crate::db::Database;

pub struct JsonUserRepo(pub Arc<Database>);

#[async_trait]
impl UserRepo for JsonUserRepo {
    async fn find_by_username(&self, username: &str) -> DomainResult<Option<User>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard.users.get(username).cloned())
    }

    async fn list_all(&self) -> DomainResult<Vec<User>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        let mut users: Vec<User> = guard.users.values().cloned().collect();
        users.sort_by(|a, b| a.username.cmp(&b.username));
        Ok(users)
    }

    async fn insert(&self, user: User) -> DomainResult<()> {
        {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            if guard.users.contains_key(&user.username) {
                return Err(DomainError::Conflict("该账号已存在".to_string()));
            }
            guard.users.insert(user.username.clone(), user);
        }
        self.0.persist();
        Ok(())
    }

    async fn update(&self, user: User) -> DomainResult<()> {
        {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            guard.users.insert(user.username.clone(), user);
        }
        self.0.persist();
        Ok(())
    }

    async fn count_by_role(&self, role: &str) -> DomainResult<usize> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard.users.values().filter(|u| u.role == role).count())
    }
}
