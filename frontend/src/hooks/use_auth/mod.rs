use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use crate::access::Access;
use crate::routes::Route;

const SESSION_KEY: &str = "wise.session";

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

/// Handle to the signed-in session. `App` provides it; pages get it with `use_auth()`.
#[derive(Clone, Copy)]
pub struct Auth {
    session: Signal<Option<Session>>,
}

/// Load any session already in this tab and share it with every page below.
pub fn use_auth_provider() -> Auth {
    use_context_provider(|| Auth {
        session: Signal::new(load_session()),
    })
}

/// Get the auth handle from a page rendered under `use_auth_provider()`.
pub fn use_auth() -> Auth {
    use_context::<Auth>()
}

impl Auth {
    /// The session stored for this tab, if someone is signed in.
    pub fn session(&self) -> Option<Session> {
        self.session.read().clone()
    }

    /// Post email and password to `POST /api/auth/login` and keep the session.
    ///
    /// Staff open their department dashboard and admin opens the overview
    /// (`Session::home`). When this returns invalid credentials, the sign-in
    /// doors try the client portal.
    pub async fn sign_in(&self, email: String, password: String) -> Result<Session, AuthError> {
        let session = post_login(email, password).await?;
        store_session(&session);
        let mut slot = self.session;
        slot.set(Some(session.clone()));
        Ok(session)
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

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok()?
}

fn load_session() -> Option<Session> {
    let raw = storage()?.get_item(SESSION_KEY).ok()??;
    serde_json::from_str(&raw).ok()
}

fn store_session(session: &Session) {
    let Some(storage) = storage() else {
        return;
    };
    if let Ok(raw) = serde_json::to_string(session) {
        let _ = storage.set_item(SESSION_KEY, &raw);
    }
}
