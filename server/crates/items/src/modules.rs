//! Add-on modules (PRD M1, ARCHITECTURE §13, T6.1.1): their manifests, the registry, and turning
//! them on and off for a person or a team.
//!
//! A module's objects are items of kind `module:<key>` or `module:<key>-<name>`. A module is off
//! until its owner turns it on; while it is off for an item's owner (the person, or the team of a
//! team item), nobody has access to that item ([`access::ItemAttrs::switched_off`]), so it drops
//! out of every list, search, feed and check, and new ones cannot be created. Turning it on again
//! brings the items back as they were.
//!
//! A module's own routes go through [`gate`]: they answer 404 to someone for whom the module is
//! off personally and in each of their teams.

use std::collections::HashSet;
use std::sync::Arc;

use access::Change;
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::valid_kind;
use crate::service::ItemsService;
use crate::team_items::TeamAction;

/// What a module declares about itself (ARCHITECTURE §13). Its routes are mounted by the app
/// behind [`gate`]; progress and tracker templates come with the modules that need them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleManifest {
    /// Lowercase letters, digits and `_`, at most 30: `budget`, `subscriptions`.
    pub key: &'static str,
    /// The item kinds the module owns: `module:<key>` or `module:<key>-<name>`.
    pub item_kinds: &'static [&'static str],
}

/// A manifest the registry refuses.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RegistryError {
    #[error("module key `{0}` must be 1–30 lowercase letters, digits or `_`")]
    InvalidKey(&'static str),
    #[error("module `{0}` is registered twice")]
    DuplicateKey(&'static str),
    #[error("item kind `{kind}` of module `{key}` must be `module:{key}` or `module:{key}-<name>`")]
    InvalidKind {
        key: &'static str,
        kind: &'static str,
    },
}

/// The modules this server offers. Cheap to clone.
#[derive(Debug, Clone, Default)]
pub struct ModuleRegistry {
    manifests: Arc<Vec<ModuleManifest>>,
}

impl ModuleRegistry {
    /// A registry of `manifests`, in the order given.
    ///
    /// # Errors
    /// A malformed or repeated key, or an item kind outside the module's namespace.
    pub fn new(manifests: Vec<ModuleManifest>) -> Result<Self, RegistryError> {
        let mut keys = HashSet::new();
        for manifest in &manifests {
            let key = manifest.key;
            if !valid_key(key) {
                return Err(RegistryError::InvalidKey(key));
            }
            if !keys.insert(key) {
                return Err(RegistryError::DuplicateKey(key));
            }
            for &kind in manifest.item_kinds {
                let name = kind.strip_prefix("module:").unwrap_or_default();
                let in_namespace = name == key
                    || name
                        .strip_prefix(key)
                        .and_then(|rest| rest.strip_prefix('-'))
                        .is_some_and(|rest| !rest.is_empty());
                if !valid_kind(kind) || !in_namespace {
                    return Err(RegistryError::InvalidKind { key, kind });
                }
            }
        }
        Ok(Self {
            manifests: Arc::new(manifests),
        })
    }

    /// The registered manifests, in registration order.
    #[must_use]
    pub fn manifests(&self) -> &[ModuleManifest] {
        &self.manifests
    }

    /// The manifest registered under `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&ModuleManifest> {
        self.manifests.iter().find(|manifest| manifest.key == key)
    }
}

fn valid_key(key: &str) -> bool {
    (1..=30).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// The module an item kind belongs to: `module:budget-entry` → `budget`. `None` for a built-in
/// kind.
#[must_use]
pub fn module_key_of(kind: &str) -> Option<&str> {
    let name = kind.strip_prefix("module:")?;
    Some(name.split_once('-').map_or(name, |(key, _)| key))
}

/// A module and whether it is on (`GET /modules`, `GET /teams/{id}/modules`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ModuleState {
    pub key: String,
    /// Turned on for this owner: the person themselves, or the team.
    pub enabled: bool,
    /// The person may use it: on for them or for one of their teams ([`gate`]). For a team, the
    /// same as `enabled`.
    pub available: bool,
}

/// `PUT /modules/{key}` and `PUT /teams/{id}/modules/{key}` body.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SetModuleRequest {
    pub enabled: bool,
}

/// Who a module is turned on for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModuleOwner {
    User(Uuid),
    Team(Uuid),
}

impl ModuleOwner {
    const fn columns(self) -> (Option<Uuid>, Option<Uuid>) {
        match self {
            Self::User(id) => (Some(id), None),
            Self::Team(id) => (None, Some(id)),
        }
    }
}

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

impl ItemsService {
    /// Replaces the module registry. Without this, no module is offered.
    #[must_use]
    pub fn with_modules(mut self, modules: ModuleRegistry) -> Self {
        self.modules = modules;
        self
    }

    /// The modules this server offers.
    #[must_use]
    pub fn modules(&self) -> &ModuleRegistry {
        &self.modules
    }

    /// Every offered module and whether `actor` turned it on for themselves.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn modules_of_user(&self, actor: Uuid) -> Result<Vec<ModuleState>, AppError> {
        let teams = self.teams.teams_of(actor).await?;
        self.states(ModuleOwner::User(actor), &teams).await
    }

    /// Every offered module and whether it is on for `team`; for its members (TK5).
    ///
    /// # Errors
    /// [`AppError::NotFound`] outside the team, or [`AppError::Internal`].
    pub async fn modules_of_team(
        &self,
        actor: Uuid,
        team: Uuid,
    ) -> Result<Vec<ModuleState>, AppError> {
        if !self.teams.is_member(team, actor).await? {
            return Err(AppError::NotFound);
        }
        self.states(ModuleOwner::Team(team), &[]).await
    }

    /// Turns a module on or off for `actor` (M1).
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a module this server does not offer, or [`AppError::Internal`].
    pub async fn set_user_module(
        &self,
        actor: Uuid,
        key: &str,
        enabled: bool,
    ) -> Result<ModuleState, AppError> {
        self.switch(actor, ModuleOwner::User(actor), key, enabled)
            .await
    }

    /// Turns a module on or off for `team` (M1); the team's admins only.
    ///
    /// # Errors
    /// [`AppError::NotFound`] outside the team or for a module this server does not offer,
    /// [`AppError::Forbidden`] for a member who is not an admin, or [`AppError::Internal`].
    pub async fn set_team_module(
        &self,
        actor: Uuid,
        team: Uuid,
        key: &str,
        enabled: bool,
    ) -> Result<ModuleState, AppError> {
        if !self.teams.is_member(team, actor).await? {
            return Err(AppError::NotFound);
        }
        if !self
            .teams
            .may(actor, team, TeamAction::ManageModules)
            .await?
        {
            return Err(AppError::Forbidden);
        }
        self.switch(actor, ModuleOwner::Team(team), key, enabled)
            .await
    }

    /// Whether `actor` may use the module's routes: it is on for them or one of their teams.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn module_available(&self, actor: Uuid, key: &str) -> Result<bool, AppError> {
        if self.modules.get(key).is_none() {
            return Ok(false);
        }
        let teams = self.teams.teams_of(actor).await?;
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM enabled_modules
                            WHERE module_key = $1 AND (user_id = $2 OR team_id = ANY($3)))",
        )
        .bind(key)
        .bind(actor)
        .bind(&teams)
        .fetch_one(&self.pool)
        .await
        .map_err(internal)
    }

    /// Refuses a new item of a module that is not offered or is off for its owner: nobody could
    /// see it (M1). Built-in kinds pass.
    pub(crate) async fn require_module_on(
        &self,
        conn: &mut sqlx::PgConnection,
        kind: &str,
        owner_user: Option<Uuid>,
        owner_team: Option<Uuid>,
    ) -> Result<(), AppError> {
        let Some(key) = module_key_of(kind) else {
            return Ok(());
        };
        let on = self.modules.get(key).is_some()
            && sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM enabled_modules
                                WHERE module_key = $1 AND (user_id = $2 OR team_id = $3))",
            )
            .bind(key)
            .bind(owner_user)
            .bind(owner_team)
            .fetch_one(&mut *conn)
            .await
            .map_err(internal)?;
        if on {
            Ok(())
        } else {
            Err(ValidationErrors::from(FieldError::new(
                "kind",
                FieldErrorCode::Invalid,
                "this module is not turned on",
            ))
            .into())
        }
    }

    /// The owner's switches; `via` are teams whose switches make a module available too.
    async fn states(&self, owner: ModuleOwner, via: &[Uuid]) -> Result<Vec<ModuleState>, AppError> {
        let (user, team) = owner.columns();
        let rows: Vec<(String, bool)> = sqlx::query_as(
            "SELECT module_key, user_id IS NOT DISTINCT FROM $1 AND team_id IS NOT DISTINCT FROM $2
             FROM enabled_modules
             WHERE (user_id IS NOT DISTINCT FROM $1 AND team_id IS NOT DISTINCT FROM $2)
                OR team_id = ANY($3)",
        )
        .bind(user)
        .bind(team)
        .bind(via)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(self
            .modules
            .manifests()
            .iter()
            .map(|manifest| {
                let mine = rows.iter().filter(|(key, _)| key == manifest.key);
                ModuleState {
                    key: manifest.key.to_owned(),
                    enabled: mine.clone().any(|(_, own)| *own),
                    available: mine.count() > 0,
                }
            })
            .collect())
    }

    /// Stores the switch and recomputes the owner's items of the module in one transaction, so
    /// their access goes and comes with it.
    async fn switch(
        &self,
        actor: Uuid,
        owner: ModuleOwner,
        key: &str,
        enabled: bool,
    ) -> Result<ModuleState, AppError> {
        let manifest = self.modules.get(key).ok_or(AppError::NotFound)?;
        let (user, team) = owner.columns();
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let changed = if enabled {
            sqlx::query(
                "INSERT INTO enabled_modules (module_key, user_id, team_id, enabled_by, enabled_at)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT DO NOTHING",
            )
            .bind(key)
            .bind(user)
            .bind(team)
            .bind(actor)
            .bind(self.clock.now())
            .execute(&mut *tx)
            .await
        } else {
            sqlx::query(
                "DELETE FROM enabled_modules WHERE module_key = $1
                     AND user_id IS NOT DISTINCT FROM $2 AND team_id IS NOT DISTINCT FROM $3",
            )
            .bind(key)
            .bind(user)
            .bind(team)
            .execute(&mut *tx)
            .await
        }
        .map_err(internal)?
        .rows_affected()
            > 0;
        if changed {
            let items: Vec<Uuid> = sqlx::query_scalar(
                "SELECT id FROM items
                 WHERE (kind = 'module:' || $1 OR kind LIKE 'module:' || $1 || '-%')
                   AND owner_user_id IS NOT DISTINCT FROM $2
                   AND owner_team_id IS NOT DISTINCT FROM $3",
            )
            .bind(manifest.key)
            .bind(user)
            .bind(team)
            .fetch_all(&mut *tx)
            .await
            .map_err(internal)?;
            for item in items {
                self.access
                    .recompute(&mut tx, Change::Item(item))
                    .await
                    .map_err(internal)?;
            }
        }
        tx.commit().await.map_err(internal)?;
        let via = match owner {
            ModuleOwner::User(user) => self.teams.teams_of(user).await?,
            ModuleOwner::Team(_) => Vec::new(),
        };
        self.states(owner, &via)
            .await?
            .into_iter()
            .find(|state| state.key == manifest.key)
            .ok_or(AppError::NotFound)
    }
}

/// State of [`gate`]: whose module the routes belong to.
#[derive(Clone)]
pub struct ModuleGate {
    pub key: &'static str,
    pub items: ItemsService,
    pub identity: IdentityService,
}

impl axum::extract::FromRef<ModuleGate> for IdentityService {
    fn from_ref(gate: &ModuleGate) -> Self {
        gate.identity.clone()
    }
}

/// Middleware for a module's routes: 404 unless the module is on for the caller or one of their
/// teams (M1). Mount with `axum::middleware::from_fn_with_state(ModuleGate { .. }, gate)`.
///
/// # Errors
/// [`AppError::NotFound`] while the module is off, or the authentication error.
pub async fn gate(
    State(gate): State<ModuleGate>,
    Authenticated(auth): Authenticated,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    if gate
        .items
        .module_available(auth.user_id.as_uuid(), gate.key)
        .await?
    {
        Ok(next.run(request).await)
    } else {
        Err(AppError::NotFound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUDGET: ModuleManifest = ModuleManifest {
        key: "budget",
        item_kinds: &["module:budget", "module:budget-category"],
    };

    #[test]
    fn m1_kinds_belong_to_the_module_before_the_dash() {
        assert_eq!(module_key_of("module:budget"), Some("budget"));
        assert_eq!(module_key_of("module:budget-category"), Some("budget"));
        assert_eq!(module_key_of("task"), None);
    }

    #[test]
    fn m1_the_registry_refuses_malformed_manifests() {
        let registry = ModuleRegistry::new(vec![BUDGET]).unwrap();
        assert_eq!(registry.get("budget"), Some(&BUDGET));
        assert_eq!(registry.get("calories"), None);
        assert_eq!(registry.manifests(), [BUDGET]);

        assert_eq!(
            ModuleRegistry::new(vec![BUDGET, BUDGET]).unwrap_err(),
            RegistryError::DuplicateKey("budget")
        );
        let long: &'static str = "x".repeat(31).leak();
        for key in ["", "Budget", "bud-get", long] {
            let manifest = ModuleManifest {
                key,
                item_kinds: &[],
            };
            assert_eq!(
                ModuleRegistry::new(vec![manifest]).unwrap_err(),
                RegistryError::InvalidKey(key)
            );
        }
        for kind in [
            "module:calories",
            "task",
            "module:budgets",
            "module:budget-",
        ] {
            let kinds: &'static [&'static str] = Box::leak(Box::new([kind]));
            let manifest = ModuleManifest {
                key: "budget",
                item_kinds: kinds,
            };
            assert_eq!(
                ModuleRegistry::new(vec![manifest]).unwrap_err(),
                RegistryError::InvalidKind {
                    key: "budget",
                    kind
                }
            );
        }
    }
}
