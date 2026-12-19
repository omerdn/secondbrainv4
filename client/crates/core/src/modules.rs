//! Extra modules (PRD `M1`, ARCHITECTURE §13): which the user may use. A module's screen is offered
//! only while it is; its objects are not seen at all while it is off (the server hides them).

use crate::contracts::items::ModuleState;
use crate::state::{Query, Topic};

/// The modules and whether the user may use them.
pub fn modules() -> Query<Vec<ModuleState>> {
    Query::new("/modules").about(Topic::Modules)
}

/// The keys of the modules the user may use now.
pub fn available(modules: &[ModuleState]) -> Vec<String> {
    modules
        .iter()
        .filter(|module| module.available)
        .map(|module| module.key.clone())
        .collect()
}

/// Whether `key` is among the modules the user may use; `None` until the server has said.
pub fn is_on(modules: Option<&[ModuleState]>, key: &str) -> Option<bool> {
    modules.map(|modules| available(modules).iter().any(|on| on == key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::Screen;

    fn module(key: &str, available: bool) -> ModuleState {
        ModuleState {
            key: key.into(),
            enabled: available,
            available,
        }
    }

    #[test]
    fn m1_only_available_modules_count() {
        let all = [module("budget", true), module("calories", false)];
        let on = available(&all);
        assert_eq!(on, ["budget"]);
        assert!(Screen::Budget.shown_with(&on));
        assert!(!Screen::Budget.shown_with(&[]));
        assert!(Screen::Tasks.shown_with(&[]));
        assert_eq!(is_on(Some(&all), "calories"), Some(false));
        assert_eq!(is_on(Some(&all), "budget"), Some(true));
        assert_eq!(is_on(None, "budget"), None);
    }
}
