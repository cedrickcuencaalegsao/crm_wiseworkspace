use std::rc::Rc;

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use serde_json::json;
use sha2::{Digest, Sha256};
use shared::APP_NAME;

use crate::api_url;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::hyperlink::Hyperlink;
use crate::components::icons::{self, Icon};
use crate::components::owly::use_owly;
use crate::hooks::use_auth::{after_staff_sign_in, take_portal_redirect, use_auth, AuthStatus};
use crate::routes::Route;

const OTP_LEN: usize = 6;
const RESEND_SECONDS: u32 = 60;
const MIN_PASSWORD_LEN: usize = 8;

/// Use the real auth API for request access, forgot password, OTP and reset.
/// Set to true only to preview these pages without the backend.
/// Every sign-in door tries the workspace login first. Staff and admin open
/// `/dashboard`. A client account opens `/portal` only after
/// `POST /api/auth/client/login` succeeds.
const MOCK_AUTH_BACKEND: bool = false;

/// What Owly says once the new password is saved.
const PASSWORD_UPDATED_MESSAGE: &str =
    "Password updated! You can now sign in with your new password.";

const RESET_EMAIL_KEY: &str = "wise.reset_email";
const RESET_CODE_KEY: &str = "wise.reset_code";

/// Simple shape check: something@something.something
fn is_valid_email(email: &str) -> bool {
    match email.split_once('@') {
        Some((user, domain)) => {
            !user.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        }
        None => false,
    }
}

// ---------------------------------------------------------------------
// Reset-flow session helpers (this tab only, cleared when it closes)
// ---------------------------------------------------------------------

/// SHA-256 of the email (trimmed, lowercased) as hex, used in the URL instead of the email.
fn email_hash(email: &str) -> String {
    Sha256::digest(email.trim().to_lowercase().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn session_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok()?
}

fn remember_reset_email(email: &str) {
    if let Some(s) = session_storage() {
        let _ = s.set_item(RESET_EMAIL_KEY, email);
    }
}

/// Get the stored email back, only if it matches the hash in the URL.
fn reset_email_for(token: &str) -> Option<String> {
    let email = session_storage()?.get_item(RESET_EMAIL_KEY).ok()??;
    (email_hash(&email) == token).then_some(email)
}

/// True when the reset-password URL carries a link token from an access-approval email
/// ("set-" followed by 64 hex characters). The forgot-password flow puts a plain
/// 64-character hash of the email in the same query value, so the prefix tells them apart.
fn is_password_link_token(token: &str) -> bool {
    token
        .trim()
        .strip_prefix("set-")
        .is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Remember the verified OTP so ResetPassword can prove it to the server.
fn remember_reset_code(code: &str) {
    if let Some(s) = session_storage() {
        let _ = s.set_item(RESET_CODE_KEY, code);
    }
}

fn reset_code() -> Option<String> {
    session_storage()?.get_item(RESET_CODE_KEY).ok()?
}

fn clear_reset_session() {
    if let Some(s) = session_storage() {
        let _ = s.remove_item(RESET_EMAIL_KEY);
        let _ = s.remove_item(RESET_CODE_KEY);
    }
}

/// What Owly says after a request-access form goes through.
fn request_sent_message(name: &str, email: &str) -> String {
    format!("Thanks, {name}! An administrator will review your request and email {email} once it's approved.")
}

// =====================================================================
// Staff login
// =====================================================================
#[component]
pub fn AuthUI() -> Element {
    let nav = navigator();
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut show_password = use_signal(|| false);
    let mut loading = use_signal(|| false);
    let owly = use_owly();
    let auth = use_auth();

    use_effect(move || {
        if auth.status() != AuthStatus::SignedIn {
            return;
        }
        if let Some(session) = auth.session() {
            nav.replace(after_staff_sign_in(&session));
        }
    });

    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if loading() {
            return;
        }

        let email_val = email().trim().to_string();
        let password_val = password();

        if email_val.is_empty() || password_val.is_empty() {
            owly.error("Please enter your email and password.");
            return;
        }

        if !is_valid_email(&email_val) {
            owly.error("Please enter a valid email address.");
            return;
        }

        owly.clear();
        loading.set(true);

        let client_email = email_val.clone();
        let client_password = password_val.clone();

        spawn(async move {
            match auth.sign_in(email_val, password_val).await {
                Ok(session) => {
                    loading.set(false);
                    nav.replace(after_staff_sign_in(&session));
                }
                Err(err) if err.is_invalid_credentials() => {
                    match auth.sign_in_client(client_email, client_password).await {
                        Ok(_) => {
                            loading.set(false);
                            let dest = take_portal_redirect().unwrap_or(Route::ClientProfile {});
                            nav.replace(dest);
                        }
                        Err(client_err) => {
                            owly.error(client_err.message());
                            loading.set(false);
                        }
                    }
                }
                Err(err) => {
                    owly.error(err.message());
                    loading.set(false);
                }
            }
        });
    };

    rsx! {
        h1 {
            "Welcome to"
            br {}
            "{APP_NAME}"
        }
        p { class: "auth-subtitle", "Sign in with your work email to pick up where you left off." }

        // novalidate: turn off the browser's own popups, Owly handles the messages
        form { novalidate: true, onsubmit: on_submit,
            div { class: "auth-field",
                label { r#for: "email", "Email" }
                input {
                    id: "email",
                    r#type: "email",
                    autocomplete: "email",
                    placeholder: "you@company.com",
                    value: "{email}",
                    disabled: loading(),
                    oninput: move |e: FormEvent| email.set(e.value()),
                }
            }

            div { class: "auth-field",
                label { r#for: "password", "Password" }
                div { class: "password-field",
                    input {
                        id: "password",
                        r#type: if show_password() { "text" } else { "password" },
                        autocomplete: "current-password",
                        placeholder: "Enter your password",
                        value: "{password}",
                        disabled: loading(),
                        oninput: move |e: FormEvent| password.set(e.value()),
                    }
                    button {
                        r#type: "button",
                        class: "toggle-password",
                        "aria-label": if show_password() { "Hide password" } else { "Show password" },
                        onclick: move |_| show_password.set(!show_password()),
                        Icon {
                            svg: if show_password() { icons::EYE_OFF } else { icons::EYE },
                            size: 18,
                        }
                    }
                }
                Hyperlink { class: "auth-forgot", to: Route::ForgetPassword {},
                    "Did you forget your password?"
                }
            }

            PrimaryButton { kind: "submit", disabled: loading(), class: "auth-action",
                if loading() {
                    "Signing in..."
                } else {
                    "Sign in"
                }
            }
        }

        div { class: "auth-request-row",
            span { "No account yet?" }
            SecondaryButton {
                class: "auth-request",
                onclick: move |_| {
                    nav.push(Route::RequestAccess {});
                },
                "Request access"
            }
        }

    }
}

// =====================================================================
// Admin login
// =====================================================================
#[component]
pub fn AdminAuth() -> Element {
    let nav = navigator();
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut show_password = use_signal(|| false);
    let mut loading = use_signal(|| false);
    let owly = use_owly();
    let auth = use_auth();

    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if loading() {
            return;
        }

        let email_val = email().trim().to_string();
        let password_val = password();

        if email_val.is_empty() || password_val.is_empty() {
            owly.error("Please enter your email and password.");
            return;
        }

        if !is_valid_email(&email_val) {
            owly.error("Please enter a valid email address.");
            return;
        }

        owly.clear();
        loading.set(true);

        let client_email = email_val.clone();
        let client_password = password_val.clone();

        spawn(async move {
            match auth.sign_in(email_val, password_val).await {
                Ok(session) => {
                    loading.set(false);
                    nav.replace(after_staff_sign_in(&session));
                }
                Err(err) if err.is_invalid_credentials() => {
                    match auth.sign_in_client(client_email, client_password).await {
                        Ok(_) => {
                            loading.set(false);
                            let dest = take_portal_redirect().unwrap_or(Route::ClientProfile {});
                            nav.replace(dest);
                        }
                        Err(client_err) => {
                            owly.error(client_err.message());
                            loading.set(false);
                        }
                    }
                }
                Err(err) => {
                    owly.error(err.message());
                    loading.set(false);
                }
            }
        });
    };

    rsx! {
        h1 {
            "Welcome to"
            br {}
            "{APP_NAME}"
        }
        p { class: "auth-subtitle", "Sign in with your administrator email." }

        form { novalidate: true, onsubmit: on_submit,
            div { class: "auth-field",
                label { r#for: "admin-email", "Email" }
                input {
                    id: "admin-email",
                    r#type: "email",
                    autocomplete: "username",
                    placeholder: "you@company.com",
                    value: "{email}",
                    disabled: loading(),
                    oninput: move |e: FormEvent| email.set(e.value()),
                }
            }

            div { class: "auth-field",
                label { r#for: "admin-password", "Password" }
                div { class: "password-field",
                    input {
                        id: "admin-password",
                        r#type: if show_password() { "text" } else { "password" },
                        autocomplete: "current-password",
                        placeholder: "Enter your password",
                        value: "{password}",
                        disabled: loading(),
                        oninput: move |e: FormEvent| password.set(e.value()),
                    }
                    button {
                        r#type: "button",
                        class: "toggle-password",
                        "aria-label": if show_password() { "Hide password" } else { "Show password" },
                        onclick: move |_| show_password.set(!show_password()),
                        Icon {
                            svg: if show_password() { icons::EYE_OFF } else { icons::EYE },
                            size: 18,
                        }
                    }
                }
            }

            PrimaryButton { kind: "submit", disabled: loading(), class: "auth-action",
                if loading() {
                    "Signing in..."
                } else {
                    "Sign in"
                }
            }
        }

    }
}

// =====================================================================
// Client login
// =====================================================================
#[component]
pub fn ClientAuth() -> Element {
    let nav = navigator();
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut show_password = use_signal(|| false);
    let mut loading = use_signal(|| false);
    let owly = use_owly();
    let auth = use_auth();

    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if loading() {
            return;
        }

        let email_val = email().trim().to_string();
        let password_val = password();

        if email_val.is_empty() || password_val.is_empty() {
            owly.error("Please enter your email and password.");
            return;
        }

        if !is_valid_email(&email_val) {
            owly.error("Please enter a valid email address.");
            return;
        }

        owly.clear();
        loading.set(true);

        let client_email = email_val.clone();
        let client_password = password_val.clone();

        spawn(async move {
            match auth.sign_in(email_val, password_val).await {
                Ok(session) => {
                    loading.set(false);
                    nav.replace(session.home());
                }
                Err(err) if err.is_invalid_credentials() => {
                    match auth.sign_in_client(client_email, client_password).await {
                        Ok(_) => {
                            loading.set(false);
                            let dest = take_portal_redirect().unwrap_or(Route::ClientProfile {});
                            nav.replace(dest);
                        }
                        Err(client_err) => {
                            owly.error(client_err.message());
                            loading.set(false);
                        }
                    }
                }
                Err(err) => {
                    owly.error(err.message());
                    loading.set(false);
                }
            }
        });
    };

    rsx! {
        h1 {
            "Welcome to"
            br {}
            "{APP_NAME}"
        }
        p { class: "auth-subtitle", "Sign in with the email on your application." }

        form { novalidate: true, onsubmit: on_submit,
            div { class: "auth-field",
                label { r#for: "client-email", "Email" }
                input {
                    id: "client-email",
                    r#type: "email",
                    autocomplete: "email",
                    placeholder: "you@email.com",
                    value: "{email}",
                    disabled: loading(),
                    oninput: move |e: FormEvent| email.set(e.value()),
                }
            }

            div { class: "auth-field",
                label { r#for: "client-password", "Password" }
                div { class: "password-field",
                    input {
                        id: "client-password",
                        r#type: if show_password() { "text" } else { "password" },
                        autocomplete: "current-password",
                        placeholder: "Enter your password",
                        value: "{password}",
                        disabled: loading(),
                        oninput: move |e: FormEvent| password.set(e.value()),
                    }
                    button {
                        r#type: "button",
                        class: "toggle-password",
                        "aria-label": if show_password() { "Hide password" } else { "Show password" },
                        onclick: move |_| show_password.set(!show_password()),
                        Icon {
                            svg: if show_password() { icons::EYE_OFF } else { icons::EYE },
                            size: 18,
                        }
                    }
                }
            }

            PrimaryButton { kind: "submit", disabled: loading(), class: "auth-action",
                if loading() {
                    "Signing in..."
                } else {
                    "Sign in"
                }
            }
        }

        div { class: "auth-link-row",
            Hyperlink { to: Route::Landing {}, "Back" }
        }
    }
}

// =====================================================================
// Request access: new users ask an administrator for an account
// =====================================================================
#[component]
pub fn RequestAccess() -> Element {
    let nav = navigator();
    let mut name = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut team = use_signal(String::new);
    let mut reason = use_signal(String::new);
    let mut loading = use_signal(|| false);
    let owly = use_owly();
    let mut sent = use_signal(|| false);

    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if loading() {
            return;
        }

        let name_val = name().trim().to_string();
        let email_val = email().trim().to_string();
        let team_val = team().trim().to_string();
        let reason_val = reason().trim().to_string();

        if name_val.is_empty() || email_val.is_empty() {
            owly.error("Please enter your name and work email.");
            return;
        }

        if !is_valid_email(&email_val) {
            owly.error("Please enter a valid email address.");
            return;
        }

        owly.clear();

        if MOCK_AUTH_BACKEND {
            owly.success(request_sent_message(&name_val, &email_val));
            sent.set(true);
            return;
        }

        loading.set(true);

        spawn(async move {
            let res = reqwest::Client::new()
                .post(api_url("/api/auth/request-access"))
                .json(&json!({
                    "name": name_val,
                    "email": email_val,
                    "team": team_val,
                    "reason": reason_val,
                }))
                .send()
                .await;

            match res {
                Ok(r) if r.status().is_success() => {
                    owly.success(request_sent_message(&name_val, &email_val));
                    sent.set(true);
                }
                Ok(r) if r.status().as_u16() == 409 => {
                    owly.error("There's already an account or a pending request for this email.")
                }
                Ok(r) => owly.error(format!("Request failed ({}).", r.status())),
                Err(_) => owly.error("Can't reach the server. Please try again."),
            }

            loading.set(false);
        });
    };

    // The confirmation itself is Owly's job (green bubble); the panel only offers the way out.
    if sent() {
        return rsx! {
            h1 { "Request sent" }
            PrimaryButton {
                class: "auth-action",
                onclick: move |_| {
                    nav.push(Route::AuthUI {});
                },
                "Back to login"
            }
        };
    }

    rsx! {
        h1 { "Request access" }
        p { class: "auth-subtitle",
            "Tell us who you are and an administrator will review your request."
        }

        form { novalidate: true, onsubmit: on_submit,
            div { class: "auth-field",
                label { r#for: "name", "Full name" }
                input {
                    id: "name",
                    r#type: "text",
                    autocomplete: "name",
                    placeholder: "Juan Dela Cruz",
                    value: "{name}",
                    disabled: loading(),
                    oninput: move |e: FormEvent| name.set(e.value()),
                }
            }

            div { class: "auth-field",
                label { r#for: "email", "Work email" }
                input {
                    id: "email",
                    r#type: "email",
                    autocomplete: "email",
                    placeholder: "you@company.com",
                    value: "{email}",
                    disabled: loading(),
                    oninput: move |e: FormEvent| email.set(e.value()),
                }
            }

            div { class: "auth-field",
                label { r#for: "team",
                    "Team or department "
                    span { class: "auth-optional", "(optional)" }
                }
                input {
                    id: "team",
                    r#type: "text",
                    autocomplete: "organization-title",
                    placeholder: "e.g. Sales, Visa Processing",
                    value: "{team}",
                    disabled: loading(),
                    oninput: move |e: FormEvent| team.set(e.value()),
                }
            }

            div { class: "auth-field",
                label { r#for: "reason",
                    "Why do you need access? "
                    span { class: "auth-optional", "(optional)" }
                }
                textarea {
                    id: "reason",
                    rows: "3",
                    placeholder: "A short note for the administrator",
                    value: "{reason}",
                    disabled: loading(),
                    oninput: move |e: FormEvent| reason.set(e.value()),
                }
            }

            PrimaryButton { kind: "submit", disabled: loading(), class: "auth-action",
                if loading() {
                    "Sending..."
                } else {
                    "Send request"
                }
            }
        }

        div { class: "auth-link-row",
            span { "Already have an account? " }
            Hyperlink { to: Route::AuthUI {}, "Sign in" }
        }
    }
}

// =====================================================================
// Forgot password: ask for the email, send a code, go to ConfirmOTP
// =====================================================================
#[component]
pub fn ForgetPassword() -> Element {
    let nav = navigator();
    let mut email = use_signal(String::new);
    let mut loading = use_signal(|| false);
    let owly = use_owly();

    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if loading() {
            return;
        }

        let email_val = email().trim().to_string();
        if email_val.is_empty() {
            owly.error("Please enter your email.");
            return;
        }

        if !is_valid_email(&email_val) {
            owly.error("Please enter a valid email address.");
            return;
        }

        if MOCK_AUTH_BACKEND {
            remember_reset_email(&email_val);
            nav.push(Route::ConfirmOTP {
                token: email_hash(&email_val),
                email: None,
            });
            return;
        }

        owly.clear();
        loading.set(true);

        spawn(async move {
            let res = reqwest::Client::new()
                .post(api_url("/api/auth/forgot-password"))
                .json(&json!({ "email": email_val }))
                .send()
                .await;

            match res {
                // The backend should answer success whether or not the account exists,
                // so this form can't be used to check which emails are registered.
                Ok(r) if r.status().is_success() => {
                    loading.set(false);
                    remember_reset_email(&email_val);
                    nav.push(Route::ConfirmOTP {
                        token: email_hash(&email_val),
                        email: None,
                    });
                    return;
                }
                Ok(r) => owly.error(format!("Request failed ({}).", r.status())),
                Err(_) => owly.error("Can't reach the server. Please try again."),
            }

            loading.set(false);
        });
    };

    rsx! {
        h1 { "Forgot password" }
        p { class: "auth-subtitle",
            "Enter your email and we'll send you a 6-digit code to reset your password."
        }

        form { novalidate: true, onsubmit: on_submit,
            div { class: "auth-field",

                label { r#for: "email", "Email" }
                input {
                    id: "email",
                    r#type: "email",
                    autocomplete: "email",
                    placeholder: "you@company.com",
                    value: "{email}",
                    disabled: loading(),
                    oninput: move |e: FormEvent| email.set(e.value()),
                }
            }

            PrimaryButton { kind: "submit", disabled: loading(), class: "auth-action",
                if loading() {
                    "Sending..."
                } else {
                    "Send code"
                }
            }
        }

        div { class: "auth-link-row",
            Hyperlink { to: Route::AuthUI {}, "Back to login" }
        }
    }
}

// =====================================================================
// Confirm OTP: six boxes, auto-advance, paste, backspace, resend cooldown
// =====================================================================
#[component]
pub fn ConfirmOTP(token: String, email: Option<String>) -> Element {
    let nav = navigator();
    // Opened from the approval email: the link carries the email, so remember it
    // for this tab the same way the forgot-password page does.
    let email = match reset_email_for(&token) {
        Some(stored) => stored,
        None => {
            let linked = email.unwrap_or_default().trim().to_lowercase();
            if !linked.is_empty() && is_valid_email(&linked) && email_hash(&linked) == token {
                remember_reset_email(&linked);
                linked
            } else {
                String::new()
            }
        }
    };
    let mut digits = use_signal(|| vec![String::new(); OTP_LEN]);
    let mut inputs = use_signal(|| vec![None::<Rc<MountedData>>; OTP_LEN]);
    let mut loading = use_signal(|| false);
    let mut resending = use_signal(|| false);
    let owly = use_owly();
    let mut cooldown = use_signal(|| RESEND_SECONDS);

    // Count the resend cooldown down once a second while the page is open.
    use_future(move || async move {
        loop {
            TimeoutFuture::new(1_000).await;
            if cooldown() > 0 {
                cooldown.set(cooldown() - 1);
            }
        }
    });

    // Move the cursor to box `i`.
    let focus = move |i: usize| {
        if let Some(Some(el)) = inputs.read().get(i).cloned() {
            spawn(async move {
                let _ = el.set_focus(true).await;
            });
        }
    };

    let submit_email = email.clone();
    let submit_token = token.clone();
    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if loading() {
            return;
        }

        let code: String = digits.read().concat();
        if code.len() < OTP_LEN {
            owly.error("Please enter the 6-digit code.");
            return;
        }

        owly.clear();
        let next_token = submit_token.clone();

        if MOCK_AUTH_BACKEND {
            remember_reset_code(&code);
            nav.push(Route::ResetPassword { token: next_token });
            return;
        }

        loading.set(true);
        let email_val = submit_email.clone();

        spawn(async move {
            let res = reqwest::Client::new()
                .post(api_url("/api/auth/verify-otp"))
                .json(&json!({ "email": email_val, "code": code }))
                .send()
                .await;

            match res {
                Ok(r) if r.status().is_success() => {
                    loading.set(false);
                    remember_reset_code(&code);
                    nav.push(Route::ResetPassword { token: next_token });
                    return;
                }
                Ok(r) if matches!(r.status().as_u16(), 400 | 401 | 422) => {
                    owly.error("That code is incorrect or has expired.");
                    digits.set(vec![String::new(); OTP_LEN]);
                    focus(0);
                }
                Ok(r) if r.status().as_u16() == 429 => {
                    owly.error("Too many attempts. Please wait a moment and try again.");
                }
                Ok(r) => owly.error(format!("Verification failed ({}).", r.status())),
                Err(_) => owly.error("Can't reach the server. Please try again."),
            }

            loading.set(false);
        });
    };

    let resend_email = email.clone();
    let on_resend = move |_| {
        if resending() || cooldown() > 0 {
            return;
        }

        owly.clear();

        if MOCK_AUTH_BACKEND {
            owly.say("We sent you a new code (mock).");
            cooldown.set(RESEND_SECONDS);
            return;
        }

        resending.set(true);
        let email_val = resend_email.clone();

        spawn(async move {
            let res = reqwest::Client::new()
                .post(api_url("/api/auth/forgot-password"))
                .json(&json!({ "email": email_val }))
                .send()
                .await;

            match res {
                Ok(r) if r.status().is_success() => {
                    owly.say("We sent you a new code.");
                    cooldown.set(RESEND_SECONDS);
                }
                Ok(r) => owly.error(format!("Couldn't resend the code ({}).", r.status())),
                Err(_) => owly.error("Can't reach the server. Please try again."),
            }

            resending.set(false);
        });
    };

    // Opened directly without an email: send them back to start over.
    if email.trim().is_empty() && !MOCK_AUTH_BACKEND {
        return rsx! {
            h1 { "Check your email" }
            p { class: "auth-subtitle", "We need your email first so we can send you a code." }
            div { class: "auth-link-row",
                Hyperlink { to: Route::ForgetPassword {}, "Go to forgot password" }
            }
        };
    }

    rsx! {
        h1 { "Check your email" }
        p { class: "auth-subtitle",
            "We sent a 6-digit code to "
            strong {
                if email.trim().is_empty() {
                    "your email"
                } else {
                    "{email}"
                }
            }
            ". Enter it below to reset your password."
        }

        form { novalidate: true, onsubmit: on_submit,
            div { class: "auth-field",
                label { r#for: "otp-0", "Verification code" }
                div {
                    class: "otp-inputs",
                    role: "group",
                    "aria-label": "6-digit verification code",

                    for i in 0..OTP_LEN {
                        input {
                            key: "{i}",
                            id: "otp-{i}",
                            class: "otp-box",
                            r#type: "text",
                            "inputmode": "numeric",
                            autocomplete: if i == 0 { "one-time-code" } else { "off" },
                            "aria-label": format!("Digit {}", i + 1),
                            value: digits.read()[i].clone(),
                            disabled: loading(),
                            onmounted: move |e: MountedEvent| inputs.write()[i] = Some(e.data()),
                            oninput: move |e: FormEvent| {
                                owly.clear_error();
                                let typed: Vec<char> = e
                                    .value()
                                    .chars()
                                    .filter(|c| c.is_ascii_digit())
                                    .collect();

                                // Box cleared.
                                if typed.is_empty() {
                                    digits.write()[i].clear();
                                    return;
                                }

                                // One digit typed, or a new digit typed over an old one.
                                let old = digits.read()[i].chars().next();
                                let single = match (typed.len(), old) {
                                    (1, _) => Some(typed[0]),
                                    (2, Some(o)) => Some(if typed[0] == o { typed[1] } else { typed[0] }),
                                    _ => None,
                                };
                                if let Some(d) = single {
                                    digits.write()[i] = d.to_string();
                                    if i + 1 < OTP_LEN {
                                        focus(i + 1);
                                    }
                                    return;
                                }

                                // Pasted or autofilled: spread the digits across the boxes.
                                let start = if typed.len() >= OTP_LEN { 0 } else { i };
                                let mut last = start;
                                {
                                    let mut d = digits.write();
                                    for (k, c) in typed.iter().take(OTP_LEN - start).enumerate() {
                                        d[start + k] = c.to_string();
                                        last = start + k;
                                    }
                                }
                                focus((last + 1).min(OTP_LEN - 1));
                            },
                            onkeydown: move |e: KeyboardEvent| match e.key() {
                                Key::Backspace if digits.read()[i].is_empty() && i > 0 => {
                                    e.prevent_default();
                                    digits.write()[i - 1].clear();
                                    focus(i - 1);
                                }
                                Key::ArrowLeft if i > 0 => {
                                    e.prevent_default();
                                    focus(i - 1);
                                }
                                Key::ArrowRight if i + 1 < OTP_LEN => {
                                    e.prevent_default();
                                    focus(i + 1);
                                }
                                _ => {}
                            },
                        }
                    }
                }
            }

            PrimaryButton { kind: "submit", disabled: loading(), class: "auth-action",
                if loading() {
                    "Verifying..."
                } else {
                    "Verify code"
                }
            }
        }

        div { class: "otp-resend-row",
            span { "Didn't get the code?" }
            button {
                r#type: "button",
                class: "otp-resend",
                disabled: resending() || cooldown() > 0,
                onclick: on_resend,
                if resending() {
                    "Sending..."
                } else if cooldown() > 0 {
                    "Resend in {cooldown}s"
                } else {
                    "Resend code"
                }
            }
        }

        div { class: "auth-link-row",
            Hyperlink { to: Route::ForgetPassword {}, "Use a different email" }
        }
    }
}

// =====================================================================
// Reset password: new password + confirm, live rules checklist
// =====================================================================
#[component]
pub fn ResetPassword(token: String) -> Element {
    let nav = navigator();
    let email = reset_email_for(&token).unwrap_or_default();
    let code = reset_code().unwrap_or_default();
    // Opened from the link in an access-approval email: the token is the secret
    // from the link, so no code and no earlier step in this browser are needed.
    let from_link = (email.trim().is_empty() || code.is_empty()) && is_password_link_token(&token);
    let link_missing = !from_link && (email.trim().is_empty() || code.is_empty());

    let mut password = use_signal(String::new);
    let mut confirm = use_signal(String::new);
    let mut show_password = use_signal(|| false);
    let mut loading = use_signal(|| false);
    let owly = use_owly();
    let mut done = use_signal(|| false);

    // Live password rules
    let pw = password();
    let has_len = pw.chars().count() >= MIN_PASSWORD_LEN;
    let has_letter = pw.chars().any(|c| c.is_alphabetic());
    let has_number = pw.chars().any(|c| c.is_ascii_digit());
    let matches = !pw.is_empty() && pw == confirm();

    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if loading() {
            return;
        }

        let password_val = password();
        if password_val.is_empty() || confirm().is_empty() {
            owly.error("Please enter and confirm your new password.");
            return;
        }
        if !(has_len && has_letter && has_number) {
            owly.error("Your password doesn't meet all the rules yet.");
            return;
        }
        if password_val != confirm() {
            owly.error("The passwords don't match.");
            return;
        }

        owly.clear();

        if MOCK_AUTH_BACKEND {
            clear_reset_session();
            owly.success(PASSWORD_UPDATED_MESSAGE);
            done.set(true);
            return;
        }

        loading.set(true);
        let email_val = email.clone();
        let code_val = code.clone();
        let link_token = token.clone();

        spawn(async move {
            let res = if from_link {
                reqwest::Client::new()
                    .post(api_url("/api/auth/reset-password-link"))
                    .json(&json!({
                        "token": link_token,
                        "password": password_val,
                    }))
                    .send()
                    .await
            } else {
                reqwest::Client::new()
                    .post(api_url("/api/auth/reset-password"))
                    .json(&json!({
                        "email": email_val,
                        "code": code_val,
                        "password": password_val,
                    }))
                    .send()
                    .await
            };

            match res {
                Ok(r) if r.status().is_success() => {
                    clear_reset_session();
                    owly.success(PASSWORD_UPDATED_MESSAGE);
                    done.set(true);
                }
                Ok(r) if from_link && matches!(r.status().as_u16(), 400 | 401 | 410) => {
                    owly.error("This password link is invalid, has expired, or was already used. Ask an administrator to send a new one, or use Forgot password.");
                }
                Ok(r) if matches!(r.status().as_u16(), 400 | 401 | 410 | 422) => {
                    owly.error("This reset session has expired. Please request a new code.");
                }
                Ok(r) => owly.error(format!("Reset failed ({}).", r.status())),
                Err(_) => owly.error("Can't reach the server. Please try again."),
            }

            loading.set(false);
        });
    };

    if done() {
        return rsx! {
            h1 { "Password updated" }
            PrimaryButton {
                class: "auth-action",
                onclick: move |_| {
                    nav.push(Route::AuthUI {});
                },
                "Back to login"
            }
        };
    }

    // Opened without going through the OTP step.
    if link_missing && !MOCK_AUTH_BACKEND {
        return rsx! {
            h1 { "Reset password" }
            p { class: "auth-subtitle",
                "This reset session has expired. Please request a new code to continue."
            }
            div { class: "auth-link-row",
                Hyperlink { to: Route::ForgetPassword {}, "Go to forgot password" }
            }
        };
    }

    rsx! {
        h1 { "Reset password" }
        p { class: "auth-subtitle", "Choose a new password you haven't used before." }

        form { novalidate: true, onsubmit: on_submit,
            div { class: "auth-field",
                label { r#for: "new-password", "New password" }
                div { class: "password-field",
                    input {
                        id: "new-password",
                        r#type: if show_password() { "text" } else { "password" },
                        autocomplete: "new-password",
                        placeholder: "Enter a new password",
                        value: "{password}",
                        disabled: loading(),
                        oninput: move |e: FormEvent| password.set(e.value()),
                    }
                    button {
                        r#type: "button",
                        class: "toggle-password",
                        "aria-label": if show_password() { "Hide password" } else { "Show password" },
                        onclick: move |_| show_password.set(!show_password()),
                        Icon {
                            svg: if show_password() { icons::EYE_OFF } else { icons::EYE },
                            size: 18,
                        }
                    }
                }
            }

            div { class: "auth-field",
                label { r#for: "confirm-password", "Confirm password" }
                div { class: "password-field",
                    input {
                        id: "confirm-password",
                        r#type: if show_password() { "text" } else { "password" },
                        autocomplete: "new-password",
                        placeholder: "Type it again",
                        value: "{confirm}",
                        disabled: loading(),
                        oninput: move |e: FormEvent| confirm.set(e.value()),
                    }
                }
            }

            ul { class: "pw-rules", "aria-live": "polite",
                li { class: if has_len { "pw-rule ok" } else { "pw-rule" },
                    "At least {MIN_PASSWORD_LEN} characters"
                }
                li { class: if has_letter { "pw-rule ok" } else { "pw-rule" }, "Contains a letter" }
                li { class: if has_number { "pw-rule ok" } else { "pw-rule" }, "Contains a number" }
                li { class: if matches { "pw-rule ok" } else { "pw-rule" }, "Both passwords match" }
            }

            PrimaryButton { kind: "submit", disabled: loading(), class: "auth-action",
                if loading() {
                    "Saving..."
                } else {
                    "Reset password"
                }
            }
        }

        div { class: "auth-link-row",
            Hyperlink { to: Route::AuthUI {}, "Back to login" }
        }
    }
}

/// Maps a `next` query value to a portal route. Only portal paths are accepted,
/// so the setup link can never redirect somewhere outside the client portal.
fn portal_next_route(next: Option<&str>) -> Option<Route> {
    let raw = next?.trim();
    let decoded = raw.replace("%2F", "/").replace("%2f", "/");
    let path = decoded
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    if !path.starts_with("/portal") {
        return None;
    }
    match path {
        "/portal" => Some(Route::ClientHome {}),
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
            .filter(|id: &&str| !id.is_empty() && !id.contains('/'))
            .map(|id: &str| Route::ClientProposal { id: id.to_owned() })
            .or_else(|| {
                path.strip_prefix("/portal/contracts/")
                    .filter(|id: &&str| !id.is_empty() && !id.contains('/'))
                    .map(|id: &str| Route::ClientContract { id: id.to_owned() })
            }),
    }
}

#[component]
pub fn ClientSetPassword(token: String, next: Option<String>) -> Element {
    let nav = navigator();
    let auth = use_auth();
    let owly = use_owly();

    let mut preview = use_signal(|| None::<crate::portal_api::PortalInvitePreview>);
    let mut checking = use_signal(|| true);
    let mut invite_error = use_signal(|| None::<String>);

    let mut password = use_signal(String::new);
    let mut confirm = use_signal(String::new);
    let mut show_password = use_signal(|| false);
    let mut submitting = use_signal(|| false);

    let token_for_check = token.clone();
    use_effect(move || {
        let tok = token_for_check.trim().to_owned();
        if tok.is_empty() {
            invite_error.set(Some(
                "This setup link is missing its token. Please open the full link from your welcome email."
                    .to_owned(),
            ));
            checking.set(false);
            return;
        }
        checking.set(true);
        invite_error.set(None);
        spawn(async move {
            match crate::portal_api::preview_portal_invite(&tok).await {
                Ok(info) => {
                    preview.set(Some(info));
                    checking.set(false);
                }
                Err(msg) => {
                    invite_error.set(Some(msg));
                    checking.set(false);
                }
            }
        });
    });

    let pw = password();
    let has_len = pw.chars().count() >= MIN_PASSWORD_LEN;
    let has_letter = pw.chars().any(|c: char| c.is_alphabetic());
    let has_number = pw.chars().any(|c: char| c.is_ascii_digit());
    let matches = !pw.is_empty() && pw == confirm();

    let token_for_submit = token.clone();
    let next_for_submit = next.clone();
    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if submitting() {
            return;
        }
        let password_val = password();
        if password_val.is_empty() || confirm().is_empty() {
            owly.error("Please enter and confirm your password.");
            return;
        }
        if !(has_len && has_letter && has_number) {
            owly.error("Your password doesn't meet all the rules yet.");
            return;
        }
        if password_val != confirm() {
            owly.error("The passwords don't match.");
            return;
        }

        owly.clear();
        submitting.set(true);
        let tok = token_for_submit.clone();

        let next_dest = next_for_submit.clone();
        spawn(async move {
            match crate::portal_api::set_portal_password(&tok, &password_val).await {
                Ok(session) => {
                    auth.apply_client_session(session);
                    submitting.set(false);
                    let dest = portal_next_route(next_dest.as_deref())
                        .or_else(take_portal_redirect)
                        .unwrap_or(Route::ClientProfile {});
                    nav.replace(dest);
                }
                Err(msg) => {
                    owly.error(msg);
                    submitting.set(false);
                }
            }
        });
    };

    if checking() {
        return rsx! {
            h1 { "Setting up your portal" }
            p { class: "auth-subtitle", "Checking your setup link..." }
        };
    }

    if let Some(err) = invite_error() {
        return rsx! {
            h1 { "Setup link unavailable" }
            p { class: "auth-subtitle", "{err}" }
            div { class: "auth-link-row",
                Hyperlink { to: Route::ClientAuth {}, "Go to client sign-in" }
            }
        };
    }

    let info = preview();
    let greeting = info
        .as_ref()
        .map(|i| i.first_name.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "there".to_owned());
    let account_email = info.as_ref().map(|i| i.email.clone()).unwrap_or_default();
    let client_no = info
        .as_ref()
        .map(|i| i.client_no.clone())
        .unwrap_or_default();

    rsx! {
        h1 { "Set your portal password" }
        p { class: "auth-subtitle",
            "Welcome, {greeting}! Choose a password for {account_email} ({client_no}) to open your profile."
        }

        form { novalidate: true, onsubmit: on_submit,
            div { class: "auth-field",
                label { r#for: "portal-new-password", "New password" }
                div { class: "password-field",
                    input {
                        id: "portal-new-password",
                        r#type: if show_password() { "text" } else { "password" },
                        autocomplete: "new-password",
                        placeholder: "Choose a strong password",
                        value: "{password}",
                        disabled: submitting(),
                        oninput: move |e: FormEvent| password.set(e.value()),
                    }
                    button {
                        r#type: "button",
                        class: "toggle-password",
                        "aria-label": if show_password() { "Hide password" } else { "Show password" },
                        onclick: move |_: MouseEvent| show_password.set(!show_password()),
                        Icon {
                            svg: if show_password() { icons::EYE_OFF } else { icons::EYE },
                            size: 18,
                        }
                    }
                }
            }

            div { class: "auth-field",
                label { r#for: "portal-confirm-password", "Confirm password" }
                div { class: "password-field",
                    input {
                        id: "portal-confirm-password",
                        r#type: if show_password() { "text" } else { "password" },
                        autocomplete: "new-password",
                        placeholder: "Type it again",
                        value: "{confirm}",
                        disabled: submitting(),
                        oninput: move |e: FormEvent| confirm.set(e.value()),
                    }
                }
            }

            ul { class: "pw-rules", "aria-live": "polite",
                li { class: if has_len { "pw-rule ok" } else { "pw-rule" },
                    "At least {MIN_PASSWORD_LEN} characters"
                }
                li { class: if has_letter { "pw-rule ok" } else { "pw-rule" }, "Contains a letter" }
                li { class: if has_number { "pw-rule ok" } else { "pw-rule" }, "Contains a number" }
                li { class: if matches { "pw-rule ok" } else { "pw-rule" }, "Both passwords match" }
            }

            PrimaryButton { kind: "submit", disabled: submitting(), class: "auth-action",
                if submitting() {
                    "Activating..."
                } else {
                    "Set password & open profile"
                }
            }
        }

        div { class: "auth-link-row",
            Hyperlink { to: Route::ClientAuth {}, "Already set your password? Sign in" }
        }
    }
}
