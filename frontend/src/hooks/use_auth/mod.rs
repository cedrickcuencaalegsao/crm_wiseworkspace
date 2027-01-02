use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

use crate::access::Access;
use crate::routes::Route;

const ACTIVE_KEY: &str = "wise.active";
const LEGACY_SESSION_KEY: &str = "wise.session";
const LEGACY_WORKSPACE_KEY: &str = "wise.workspace";
const PORTAL_NEXT_KEY: &str = "wise.portal.next";
const ACCESS_REQUEST_NEXT_KEY: &str = "wise.staff.access_request_next";
/// Refresh this long before the access token expires.
const REFRESH_SKEW_MS: i64 = 30_000;
/// Retry a refresh that failed because the server could not be reached.
const REFRESH_RETRY_MS: u32 = 15_000;

/// Tokens and profile from `POST /api/auth/login`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub refresh_token: String,
    pub staff: StaffProfile,
    /// Unix time in milliseconds when `access_token` expires. Missing on older saved sessions.
    #[serde(default)]
    pub expires_at: i64,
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

/// Signed-in client portal user details returned by `/api/auth/client/*`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortalUserProfile {
    pub id: String,
    pub client_id: String,
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub client_no: String,
    #[serde(default)]
    pub preferred_language: Option<String>,
}

impl PortalUserProfile {
    pub fn full_name(&self) -> String {
        let name = format!("{} {}", self.first_name.trim(), self.last_name.trim())
            .trim()
            .to_owned();
        if name.is_empty() {
            self.email.clone()
        } else {
            name
        }
    }
}

/// Real portal session returned by `POST /api/auth/client/login`, `refresh`, or `set-password`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientSession {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub refresh_token: String,
    pub portal_user: PortalUserProfile,
    /// Unix time in milliseconds when `access_token` expires.
    #[serde(default)]
    pub expires_at: i64,
}

impl ClientSession {
    pub fn storage_id(&self) -> String {
        client_user_id(&self.portal_user.id)
    }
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
    Client { session: ClientSession },
}

struct LoadedAccount {
    session: Option<Session>,
    client: Option<ClientSession>,
}

/// Whether a staff session is ready for the dashboard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuthStatus {
    /// A stored access token is expired and a refresh is in flight.
    Restoring,
    /// A staff access token is current.
    SignedIn,
    /// No staff session. A client portal record may still be present.
    SignedOut,
}

/// Why a refresh endpoint did not return a session.
enum RefreshFailure {
    /// The server rejected the refresh token.
    Rejected,
    /// No response, or a response that is not a rejection.
    Unreachable,
}

/// Handle to the signed-in session. `App` provides it; pages get it with `use_auth()`.
#[derive(Clone, Copy)]
pub struct Auth {
    session: Signal<Option<Session>>,
    client: Signal<Option<ClientSession>>,
    status: Signal<AuthStatus>,
    /// Bumped whenever a refresh is scheduled or the session is cleared.
    refresh_gen: Signal<u64>,
    /// The boot refresh is armed once, even if `App` renders again.
    booted: Signal<bool>,
}

/// Load any session already in this tab and share it with every page below.
pub fn use_auth_provider() -> Auth {
    let loaded = load_account();
    let expired = loaded.session.as_ref().is_some_and(access_token_expired);
    let initial = if expired {
        AuthStatus::Restoring
    } else if loaded.session.is_some() {
        AuthStatus::SignedIn
    } else {
        AuthStatus::SignedOut
    };
    let pending = loaded.session.clone();
    let pending_client = loaded.client.clone();
    let auth = use_context_provider(|| Auth {
        session: Signal::new(loaded.session),
        client: Signal::new(loaded.client),
        status: Signal::new(initial),
        refresh_gen: Signal::new(0),
        booted: Signal::new(false),
    });
    let already_booted = *auth.booted.peek();
    if !already_booted {
        let mut booted = auth.booted;
        booted.set(true);
        if let Some(session) = pending {
            auth.arm_refresh(session);
        } else if let Some(client_session) = pending_client {
            auth.arm_client_refresh(client_session);
        }
    }
    auth
}

/// Get the auth handle from a page rendered under `use_auth_provider()`.
pub fn use_auth() -> Auth {
    use_context::<Auth>()
}

/// `wise.workspace.{user_id}` for the signed-in person.
pub fn workspace_storage_key(user_id: &str) -> String {
    format!("wise.workspace.{user_id}")
}

/// Remember a portal route (such as `/portal/profile`) before redirecting to `/auth/client`.
pub fn remember_portal_redirect(path: &str) {
    if !path.starts_with("/portal") {
        return;
    }
    if let Some(storage) = storage() {
        let _ = storage.set_item(PORTAL_NEXT_KEY, path);
    }
}

/// Remember an admin access-request link (from the administrator email) before an
/// unsigned visitor is sent to the staff sign-in page. Only the access requests
/// page, with an optional request id, is stored.
pub fn remember_access_request_redirect(route: &Route) {
    let Route::AdminAccessRequests { request } = route else {
        return;
    };
    let path = match request.as_deref().map(str::trim).filter(|id| !id.is_empty()) {
        Some(id) if is_safe_request_id(id) => format!("/admin/access-requests?request={id}"),
        Some(_) => return,
        None => "/admin/access-requests".to_owned(),
    };
    if let Some(storage) = storage() {
        let _ = storage.set_item(ACCESS_REQUEST_NEXT_KEY, &path);
    }
}

fn is_safe_request_id(id: &str) -> bool {
    id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// After a successful staff or admin sign-in: an administrator goes back to the
/// remembered access-request link, query included. Anyone else goes to their own
/// home, and the remembered link is dropped so it cannot send them to the admin page.
pub fn after_staff_sign_in(session: &Session) -> Route {
    // Read without clearing: the sign-in page can navigate more than once right
    // after sign-in, and every one of those must land on the same request.
    // The access requests page clears it once it opens.
    let remembered = storage().and_then(|storage| storage.get_item(ACCESS_REQUEST_NEXT_KEY).ok().flatten());
    if Access::from_session(Some(session)).admin {
        if let Some(route) = remembered.as_deref().and_then(parse_access_request_redirect) {
            return route;
        }
    } else {
        clear_access_request_redirect();
    }
    session.home()
}

/// Forget the remembered access-request link.
pub fn clear_access_request_redirect() {
    if let Some(storage) = storage() {
        let _ = storage.remove_item(ACCESS_REQUEST_NEXT_KEY);
    }
}

fn parse_access_request_redirect(path: &str) -> Option<Route> {
    if path == "/admin/access-requests" {
        return Some(Route::AdminAccessRequests { request: None });
    }
    let id = path.strip_prefix("/admin/access-requests?request=")?;
    if id.is_empty() || !is_safe_request_id(id) {
        return None;
    }
    Some(Route::AdminAccessRequests { request: Some(id.to_owned()) })
}

/// Take and clear any remembered portal destination after client sign-in.
pub fn take_portal_redirect() -> Option<Route> {
    let storage = storage()?;
    let path = storage.get_item(PORTAL_NEXT_KEY).ok().flatten()?;
    let _ = storage.remove_item(PORTAL_NEXT_KEY);
    match path.as_str() {
        "/portal/profile" => Some(Route::ClientProfile {}),
        "/portal/updates" => Some(Route::ClientUpdates {}),
        "/portal/proposals" => Some(Route::ClientProposals {}),
        "/portal/contracts" => Some(Route::ClientContracts {}),
        "/portal/payments" => Some(Route::ClientPayments {}),
        "/portal/documents" => Some(Route::ClientDocuments {}),
        "/portal/applications" => Some(Route::ClientApplications {}),
        "/portal/visa" => Some(Route::ClientVisa {}),
        "/portal/messages" => Some(Route::ClientMessages {}),
        "/portal/reminders" => Some(Route::ClientReminders {}),
        _ => path
            .strip_prefix("/portal/proposals/")
            .filter(|id| !id.is_empty())
            .map(|id| Route::ClientProposal { id: id.to_owned() })
            .or_else(|| {
                path.strip_prefix("/portal/contracts/")
                    .filter(|id| !id.is_empty())
                    .map(|id| Route::ClientContract { id: id.to_owned() })
            }),
    }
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

    /// Staff session state. `Restoring` means the shell must stay blank.
    pub fn status(&self) -> AuthStatus {
        *self.status.read()
    }

    /// Storage id of whoever is signed in: `staff:{id}` or `client:{id}`.
    pub fn user_id(&self) -> Option<String> {
        if let Some(session) = self.session.read().as_ref() {
            return Some(staff_user_id(&session.staff.id));
        }
        self.client
            .read()
            .as_ref()
            .map(|client| client.storage_id())
    }

    /// Post email and password to `POST /api/auth/login` and keep the session.
    pub async fn sign_in(&self, email: String, password: String) -> Result<Session, AuthError> {
        let mut session = post_login(email, password).await?;
        crate::state::idb::allow();
        stamp_expiry(&mut session);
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
        let mut status = self.status;
        status.set(AuthStatus::SignedIn);
        self.arm_refresh(session.clone());
        Ok(session)
    }

    /// Post email and password to `POST /api/auth/client/login` and keep the portal session.
    pub async fn sign_in_client(
        &self,
        email: String,
        password: String,
    ) -> Result<ClientSession, AuthError> {
        let session = post_client_login(email, password).await?;
        self.apply_client_session(session.clone());
        Ok(session)
    }

    /// Store a freshly issued client portal session (from login or set-password) and arm refresh.
    pub fn apply_client_session(&self, mut session: ClientSession) {
        crate::state::idb::allow();
        stamp_client_expiry(&mut session);
        let id = session.storage_id();
        store_account(
            &id,
            &StoredAccount::Client {
                session: session.clone(),
            },
        );
        set_active(&id);
        let mut slot = self.session;
        slot.set(None);
        let mut client = self.client;
        client.set(Some(session.clone()));
        let mut status = self.status;
        status.set(AuthStatus::SignedOut);
        self.arm_client_refresh(session);
    }

    /// Update the signed-in client's preferred language in memory and sessionStorage.
    pub fn set_client_language(&self, lang: &str) {
        let Some(mut current) = self.client.read().clone() else {
            return;
        };
        current.portal_user.preferred_language = Some(lang.to_owned());
        let id = current.storage_id();
        store_account(
            &id,
            &StoredAccount::Client {
                session: current.clone(),
            },
        );
        let mut client = self.client;
        client.set(Some(current));
    }

    /// Drop this person's session and sign them out.
    pub fn sign_out(&self) {
        let staff_refresh = self
            .session
            .read()
            .as_ref()
            .map(|session| session.refresh_token.clone())
            .filter(|token| !token.is_empty());
        let client_refresh = self
            .client
            .read()
            .as_ref()
            .map(|session| session.refresh_token.clone())
            .filter(|token| !token.is_empty());
        if let Some(refresh_token) = staff_refresh {
            spawn(async move {
                let _ = post_logout("/api/auth/logout", &refresh_token).await;
            });
        } else if let Some(refresh_token) = client_refresh {
            spawn(async move {
                let _ = post_logout("/api/auth/client/logout", &refresh_token).await;
            });
        }
        self.clear_local();
    }

    fn clear_local(&self) {
        crate::state::idb::block();
        clear_web_storage();
        clear_cookies();
        self.cancel_refresh();
        let mut slot = self.session;
        slot.set(None);
        let mut client = self.client;
        client.set(None);
        let mut status = self.status;
        status.set(AuthStatus::SignedOut);
        spawn(async {
            crate::state::idb::clear().await;
        });
    }

    /// Schedule a refresh for `session`, or run one now when the access token is due.
    fn arm_refresh(&self, session: Session) {
        let generation = self.cancel_refresh();
        let auth = *self;
        let delay = refresh_delay_ms(session.expires_at);
        let refresh_token = session.refresh_token;
        spawn(async move {
            if delay > 0 {
                TimeoutFuture::new(delay).await;
            }
            refresh_if_current(auth, refresh_token, generation).await;
        });
    }

    /// Schedule a refresh for a client portal session.
    fn arm_client_refresh(&self, session: ClientSession) {
        let generation = self.cancel_refresh();
        let auth = *self;
        let delay = refresh_delay_ms(session.expires_at);
        let refresh_token = session.refresh_token;
        spawn(async move {
            if delay > 0 {
                TimeoutFuture::new(delay).await;
            }
            refresh_client_if_current(auth, refresh_token, generation).await;
        });
    }

    /// Invalidate any refresh that has not finished yet. Returns the new generation.
    fn cancel_refresh(&self) -> u64 {
        let next = self.refresh_gen.peek().saturating_add(1);
        let mut gen = self.refresh_gen;
        gen.set(next);
        next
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

async fn post_client_login(email: String, password: String) -> Result<ClientSession, AuthError> {
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/auth/client/login"))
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
            .json::<ClientSession>()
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

async fn post_refresh(refresh_token: &str) -> Result<Session, RefreshFailure> {
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/auth/refresh"))
        .json(&serde_json::json!({ "refresh_token": refresh_token }))
        .send()
        .await
        .map_err(|_| RefreshFailure::Unreachable)?;
    let status = response.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err(RefreshFailure::Rejected);
    }
    if !status.is_success() {
        return Err(RefreshFailure::Unreachable);
    }
    response
        .json::<Session>()
        .await
        .map_err(|_| RefreshFailure::Unreachable)
}

async fn post_client_refresh(refresh_token: &str) -> Result<ClientSession, RefreshFailure> {
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/auth/client/refresh"))
        .json(&serde_json::json!({ "refresh_token": refresh_token }))
        .send()
        .await
        .map_err(|_| RefreshFailure::Unreachable)?;
    let status = response.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err(RefreshFailure::Rejected);
    }
    if !status.is_success() {
        return Err(RefreshFailure::Unreachable);
    }
    response
        .json::<ClientSession>()
        .await
        .map_err(|_| RefreshFailure::Unreachable)
}

async fn post_logout(path: &str, refresh_token: &str) -> Result<(), ()> {
    reqwest::Client::new()
        .post(crate::api_url(path))
        .json(&serde_json::json!({ "refresh_token": refresh_token }))
        .send()
        .await
        .map(|_| ())
        .map_err(|_| ())
}

async fn refresh_if_current(auth: Auth, refresh_token: String, generation: u64) {
    if !generation_is(auth, generation) || !session_is(auth, &refresh_token) {
        return;
    }
    match post_refresh(&refresh_token).await {
        Ok(mut session) => {
            if !generation_is(auth, generation) || !session_is(auth, &refresh_token) {
                return;
            }
            crate::state::idb::allow();
            stamp_expiry(&mut session);
            let id = staff_user_id(&session.staff.id);
            store_account(
                &id,
                &StoredAccount::Staff {
                    session: session.clone(),
                },
            );
            set_active(&id);
            let mut slot = auth.session;
            slot.set(Some(session.clone()));
            let mut status = auth.status;
            status.set(AuthStatus::SignedIn);
            auth.arm_refresh(session);
        }
        Err(RefreshFailure::Rejected) => {
            logout_if_current(auth, &refresh_token, generation);
        }
        Err(RefreshFailure::Unreachable) => {
            if !generation_is(auth, generation) || !session_is(auth, &refresh_token) {
                return;
            }
            let expired = auth
                .session
                .peek()
                .as_ref()
                .is_some_and(access_token_expired);
            if expired {
                logout_if_current(auth, &refresh_token, generation);
                return;
            }
            let refresh_token = refresh_token.clone();
            spawn(async move {
                TimeoutFuture::new(REFRESH_RETRY_MS).await;
                refresh_if_current(auth, refresh_token, generation).await;
            });
        }
    }
}

async fn refresh_client_if_current(auth: Auth, refresh_token: String, generation: u64) {
    if !generation_is(auth, generation) || !client_session_is(auth, &refresh_token) {
        return;
    }
    match post_client_refresh(&refresh_token).await {
        Ok(mut session) => {
            if !generation_is(auth, generation) || !client_session_is(auth, &refresh_token) {
                return;
            }
            crate::state::idb::allow();
            stamp_client_expiry(&mut session);
            let id = session.storage_id();
            store_account(
                &id,
                &StoredAccount::Client {
                    session: session.clone(),
                },
            );
            set_active(&id);
            let mut client = auth.client;
            client.set(Some(session.clone()));
            auth.arm_client_refresh(session);
        }
        Err(RefreshFailure::Rejected) => {
            if generation_is(auth, generation) && client_session_is(auth, &refresh_token) {
                auth.clear_local();
            }
        }
        Err(RefreshFailure::Unreachable) => {
            if !generation_is(auth, generation) || !client_session_is(auth, &refresh_token) {
                return;
            }
            let expired = auth
                .client
                .peek()
                .as_ref()
                .is_some_and(|c| c.expires_at == 0 || c.expires_at <= now_ms());
            if expired {
                auth.clear_local();
                return;
            }
            let refresh_token = refresh_token.clone();
            spawn(async move {
                TimeoutFuture::new(REFRESH_RETRY_MS).await;
                refresh_client_if_current(auth, refresh_token, generation).await;
            });
        }
    }
}

fn logout_if_current(auth: Auth, refresh_token: &str, generation: u64) {
    if generation_is(auth, generation) && session_is(auth, refresh_token) {
        auth.clear_local();
    }
}

fn generation_is(auth: Auth, generation: u64) -> bool {
    *auth.refresh_gen.peek() == generation
}

fn session_is(auth: Auth, refresh_token: &str) -> bool {
    auth.session
        .peek()
        .as_ref()
        .is_some_and(|current| current.refresh_token == refresh_token)
}

fn client_session_is(auth: Auth, refresh_token: &str) -> bool {
    auth.client
        .peek()
        .as_ref()
        .is_some_and(|current| current.refresh_token == refresh_token)
}

fn access_token_expired(session: &Session) -> bool {
    session.expires_at == 0 || session.expires_at <= now_ms()
}

fn refresh_delay_ms(expires_at: i64) -> u32 {
    let remaining = expires_at
        .saturating_sub(now_ms())
        .saturating_sub(REFRESH_SKEW_MS);
    if remaining <= 0 {
        0
    } else {
        u32::try_from(remaining).unwrap_or(u32::MAX)
    }
}

fn stamp_expiry(session: &mut Session) {
    session.expires_at = now_ms().saturating_add(session.expires_in.saturating_mul(1000));
}

fn stamp_client_expiry(session: &mut ClientSession) {
    session.expires_at = now_ms().saturating_add(session.expires_in.saturating_mul(1000));
}

fn now_ms() -> i64 {
    js_sys::Date::now() as i64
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

fn client_user_id(portal_user_id: &str) -> String {
    format!("client:{}", portal_user_id.trim())
}

fn session_storage_key(user_id: &str) -> String {
    format!("wise.session.{user_id}")
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok()?
}

fn clear_web_storage() {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Ok(Some(storage)) = window.session_storage() {
        let _ = storage.clear();
    }
    if let Ok(Some(storage)) = window.local_storage() {
        let _ = storage.clear();
    }
}

fn clear_cookies() {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Ok(document) = document.dyn_into::<web_sys::HtmlDocument>() else {
        return;
    };
    let Ok(cookie) = document.cookie() else {
        return;
    };
    for part in cookie.split(';') {
        let name = part.split('=').next().unwrap_or("").trim();
        if name.is_empty() {
            continue;
        }
        let _ = document.set_cookie(&format!(
            "{name}=; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=/"
        ));
    }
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
        Ok(StoredAccount::Client { session }) => LoadedAccount {
            session: None,
            client: Some(session),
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
