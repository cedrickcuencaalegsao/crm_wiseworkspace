mod model;
mod seed;

pub use model::*;

use dioxus::prelude::*;

const STORAGE_KEY: &str = "wise.workspace";

#[derive(Clone, Copy)]
pub struct WorkspaceStore {
    data: Signal<Workspace>,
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
        persist(&data.read());
        result
    }
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok()?
}

fn load_workspace() -> Workspace {
    let Some(storage) = storage() else {
        return seed::seed();
    };
    let Ok(Some(raw)) = storage.get_item(STORAGE_KEY) else {
        return seed::seed();
    };
    serde_json::from_str(&raw).unwrap_or_else(|_| seed::seed())
}

fn persist(workspace: &Workspace) {
    let Some(storage) = storage() else {
        return;
    };
    if let Ok(raw) = serde_json::to_string(workspace) {
        let _ = storage.set_item(STORAGE_KEY, &raw);
    }
}

pub fn use_workspace_provider() {
    use_context_provider(|| WorkspaceStore {
        data: Signal::new(load_workspace()),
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
