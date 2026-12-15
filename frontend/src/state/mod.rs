mod dashboards;
pub mod idb;
mod model;
mod seed;

pub use dashboards::{
    group_items, live_stat, restore_active, restore_order, series_points, use_dashboard, Dashboard,
    LiveStat,
};
pub use model::*;

use dioxus::prelude::*;

use crate::hooks::use_auth::{use_auth, workspace_storage_key};

#[derive(Clone, Copy)]
pub struct WorkspaceStore {
    data: Signal<Workspace>,
    owner: Signal<Option<String>>,
}

impl WorkspaceStore {
    pub fn map<R>(&self, f: impl FnOnce(&Workspace) -> R) -> R {
        f(&self.data.read())
    }

    pub fn snapshot(&self) -> Workspace {
        self.data.read().clone()
    }

    /// Clone without subscribing. Use this inside effects that must not rerun on every edit.
    pub fn peek_clone(&self) -> Workspace {
        self.data.peek().clone()
    }

    pub fn update<R>(&self, f: impl FnOnce(&mut Workspace) -> R) -> R {
        let mut data = self.data;
        let result = {
            let mut workspace = data.write();
            f(&mut workspace)
        };
        let owner = self.owner.peek().clone();
        persist(&data.read(), owner.as_deref());
        result
    }
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok()?
}

fn load_workspace_for(user_id: Option<&str>) -> Workspace {
    let Some(user_id) = user_id else {
        return seed::seed();
    };
    let Some(storage) = storage() else {
        return seed::seed();
    };
    let Ok(Some(raw)) = storage.get_item(&workspace_storage_key(user_id)) else {
        return seed::seed();
    };
    serde_json::from_str(&raw).unwrap_or_else(|_| seed::seed())
}

fn persist(workspace: &Workspace, user_id: Option<&str>) {
    let Some(user_id) = user_id else {
        return;
    };
    let Some(storage) = storage() else {
        return;
    };
    if let Ok(raw) = serde_json::to_string(workspace) {
        let _ = storage.set_item(&workspace_storage_key(user_id), &raw);
    }
}

pub fn use_workspace_provider() {
    let auth = use_auth();
    let initial_id = auth.user_id();
    let owner_id = initial_id.clone();
    let load_id = initial_id;
    let store = use_context_provider(move || WorkspaceStore {
        data: Signal::new(load_workspace_for(load_id.as_deref())),
        owner: Signal::new(owner_id),
    });
    use_effect(move || {
        let next = auth.user_id();
        if store.owner.peek().as_ref() == next.as_ref() {
            return;
        }
        let loaded = load_workspace_for(next.as_deref());
        let mut owner = store.owner;
        owner.set(next);
        let mut data = store.data;
        data.set(loaded);
    });
}

pub fn use_workspace() -> WorkspaceStore {
    use_context::<WorkspaceStore>()
}

/// Writes one "viewed" audit row the first time this label is shown.
pub fn use_audit_view(label: String) {
    let store = use_workspace();
    let mut logged = use_signal(String::new);
    use_effect(use_reactive!(|label| {
        if logged.peek().as_str() == label.as_str() {
            return;
        }
        logged.set(label.clone());
        let label = label.clone();
        store.update(move |ws| ws.audit("viewed", &label));
    }));
}
