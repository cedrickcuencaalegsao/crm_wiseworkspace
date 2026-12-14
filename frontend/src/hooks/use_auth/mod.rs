use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use crate::access::Access;
use crate::routes::Route;

const ACTIVE_KEY: &str = "wise.active";
const LEGACY_SESSION_KEY: &str = "wise.session";
const LEGACY_WORKSPACE_KEY: &str = "wise.workspace";

/// Tokens and profile from `POST /api/auth/login`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub refresh_token: String,
    pub staff: StaffProfile,
}

impl Session {
    /// Department staff open their own dashboard. Admin opens the company overview.
    pub fn home(&self) -> Route {
        Access::from_session(Some(self)).home()
    }

    /// A workspace account (staff or admin), as opposed to a client portal user.
    pub fn is_workspace(&self) -> bool {
        matches!(self.staff.audience.as_str(), "staff" | "admin")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StaffProfile {
    pub id: String,
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub audience: String,
    pub assignments: Vec<Assignment>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Assignment {
    pub role: String,
    pub department_id: String,
    pub branch_id: String,
    pub is_primary: bool,
}

/// Portal account remembered in this tab. The client door is still mocked, so this
/// holds the email only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientSession {
    pub id: String,
    pub email: String,
}

#[derive(Clone, Debug)]
pub enum AuthError {
    /// The server rejected the login and sent a message to show.
    Rejected { message: String },
    /// Email or password did not match a workspace account.
    InvalidCredentials { message: String },
    /// No response, or the browser could not send the request.
    Unreachable,
}

impl AuthError {
    pub fn message(&self) -> String {
        match self {
            Self::Rejected { message } | Self::InvalidCredentials { message } => message.clone(),
            Self::Unreachable => "Can't reach the server. Please try again.".to_owned(),
        }
    }

    /// True when the workspace login failed because the email or password was wrong.
    /// The client door uses this to try a client account instead.
    pub fn is_invalid_credentials(&self) -> bool {
        matches!(self, Self::InvalidCredentials { .. })
    }
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    message: String,
}

/// Tagged slot so a client record cannot be read as a staff session.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind")]
enum StoredAccount {
    #[serde(rename = "staff")]
    Staff { session: Session },
    #[serde(rename = "client")]
    Client { email: String },
}

struct LoadedAccount {
    session: Option<Session>,
    client: Option<ClientSession>,
}

/// Handle to the signed-in session. `App` provides it; pages get it with `use_auth()`.
#[derive(Clone, Copy)]
pub struct Auth {
    session: Signal<Option<Session>>,
    client: Signal<Option<ClientSession>>,
}

/// Load any session already in this tab and share it with every page below.
pub fn use_auth_provider() -> Auth {
    let loaded = load_account();
    use_context_provider(|| Auth {
        session: Signal::new(loaded.session),
        client: Signal::new(loaded.client),
    })
}

/// Get the auth handle from a page rendered under `use_auth_provider()`.
pub fn use_auth() -> Auth {
    use_context::<Auth>()
}

/// `wise.workspace.{user_id}` for the signed-in person.
pub fn workspace_storage_key(user_id: &str) -> String {
    format!("wise.workspace.{user_id}")
}

impl Auth {
    /// The staff session stored for this tab, if a workspace account is signed in.
    pub fn session(&self) -> Option<Session> {
        self.session.read().clone()
    }

    /// The portal session stored for this tab, if a client is signed in.
    pub fn client(&self) -> Option<ClientSession> {
        self.client.read().clone()
    }

    /// Storage id of whoever is signed in: `staff:{id}` or `client:{email}`.
    pub fn user_id(&self) -> Option<String> {
        if let Some(session) = self.session.read().as_ref() {
            return Some(staff_user_id(&session.staff.id));
        }
        self.client.read().as_ref().map(|client| client.id.clone())
    }

    /// Post email and password to `POST /api/auth/login` and keep the session.
    ///
    /// Staff open their department dashboard and admin opens the overview
    /// (`Session::home`). When this returns invalid credentials, the sign-in
    /// doors try the client portal.
    pub async fn sign_in(&self, email: String, password: String) -> Result<Session, AuthError> {
        let session = post_login(email, password).await?;
        let id = staff_user_id(&session.staff.id);
        store_account(
            &id,
            &StoredAccount::Staff {
                session: session.clone(),
            },
        );
        set_active(&id);
        let mut client = self.client;
        client.set(None);
        let mut slot = self.session;
        slot.set(Some(session.clone()));
        Ok(session)
    }

    /// Remember a client portal sign-in in this tab. The server door is still mocked.
    pub fn sign_in_client(&self, email: String) {
        let email = email.trim().to_lowercase();
        if email.is_empty() {
            return;
        }
        let id = client_user_id(&email);
        store_account(
            &id,
            &StoredAccount::Client {
                email: email.clone(),
            },
        );
        set_active(&id);
        let mut slot = self.session;
        slot.set(None);
        let mut client = self.client;
        client.set(Some(ClientSession { id, email }));
    }

    /// Drop this person's session and workspace from the tab, and sign them out.
    pub fn sign_out(&self) {
        if let Some(id) = self.user_id() {
            if let Some(storage) = storage() {
                let _ = storage.remove_item(&session_storage_key(&id));
                let _ = storage.remove_item(&workspace_storage_key(id.as_str()));
                let _ = storage.remove_item(ACTIVE_KEY);
            }
        }
        let mut slot = self.session;
        slot.set(None);
        let mut client = self.client;
        client.set(None);
    }
}

async fn post_login(email: String, password: String) -> Result<Session, AuthError> {
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/auth/login"))
        .json(&serde_json::json!({
            "email": email.trim(),
            "password": password,
        }))
        .send()
        .await
        .map_err(|_| AuthError::Unreachable)?;

    let status = response.status();
    if status.is_success() {
        return response
            .json::<Session>()
            .await
            .map_err(|_| AuthError::Rejected {
                message: "Login failed.".to_owned(),
            });
    }

    let message = response
        .json::<ErrorBody>()
        .await
        .ok()
        .map(|body| body.message)
        .filter(|message| !message.trim().is_empty())
        .unwrap_or_else(|| fallback_message(status));
    if status.as_u16() == 401 {
        return Err(AuthError::InvalidCredentials { message });
    }
    Err(AuthError::Rejected { message })
}

fn fallback_message(status: reqwest::StatusCode) -> String {
    if status.as_u16() == 401 {
        "Invalid email or password.".to_owned()
    } else {
        format!("Login failed ({status}).")
    }
}

fn staff_user_id(staff_id: &str) -> String {
    format!("staff:{staff_id}")
}

fn client_user_id(email: &str) -> String {
    format!("client:{}", email.trim().to_lowercase())
}

fn session_storage_key(user_id: &str) -> String {
    format!("wise.session.{user_id}")
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok()?
}

fn load_account() -> LoadedAccount {
    migrate_legacy();
    let Some(storage) = storage() else {
        return LoadedAccount {
            session: None,
            client: None,
        };
    };
    let Ok(Some(active)) = storage.get_item(ACTIVE_KEY) else {
        return LoadedAccount {
            session: None,
            client: None,
        };
    };
    let Ok(Some(raw)) = storage.get_item(&session_storage_key(&active)) else {
        return LoadedAccount {
            session: None,
            client: None,
        };
    };
    match serde_json::from_str::<StoredAccount>(&raw) {
        Ok(StoredAccount::Staff { session }) => LoadedAccount {
            session: Some(session),
            client: None,
        },
        Ok(StoredAccount::Client { email }) => LoadedAccount {
            session: None,
            client: Some(ClientSession { id: active, email }),
        },
        Err(_) => LoadedAccount {
            session: None,
            client: None,
        },
    }
}

/// Move the old single-key session and workspace under `staff:{id}`.
fn migrate_legacy() {
    let Some(storage) = storage() else {
        return;
    };
    let Ok(Some(raw)) = storage.get_item(LEGACY_SESSION_KEY) else {
        return;
    };
    let Ok(session) = serde_json::from_str::<Session>(&raw) else {
        let _ = storage.remove_item(LEGACY_SESSION_KEY);
        return;
    };
    let id = staff_user_id(&session.staff.id);
    let session_key = session_storage_key(&id);
    let missing_session = storage.get_item(&session_key).ok().flatten().is_none();
    if missing_session {
        if let Ok(tagged) = serde_json::to_string(&StoredAccount::Staff { session }) {
            if storage.set_item(&session_key, &tagged).is_err() {
                return;
            }
        } else {
            return;
        }
    }
    let workspace_key = workspace_storage_key(&id);
    if let Ok(Some(workspace)) = storage.get_item(LEGACY_WORKSPACE_KEY) {
        let missing_workspace = storage.get_item(&workspace_key).ok().flatten().is_none();
        if missing_workspace && storage.set_item(&workspace_key, &workspace).is_err() {
            return;
        }
        let _ = storage.remove_item(LEGACY_WORKSPACE_KEY);
    }
    if storage.get_item(ACTIVE_KEY).ok().flatten().is_none() {
        let _ = storage.set_item(ACTIVE_KEY, &id);
    }
    let _ = storage.remove_item(LEGACY_SESSION_KEY);
}

fn store_account(user_id: &str, account: &StoredAccount) {
    let Some(storage) = storage() else {
        return;
    };
    if let Ok(raw) = serde_json::to_string(account) {
        let _ = storage.set_item(&session_storage_key(user_id), &raw);
    }
}

fn set_active(user_id: &str) {
    if let Some(storage) = storage() {
        let _ = storage.set_item(ACTIVE_KEY, user_id);
    }
}
