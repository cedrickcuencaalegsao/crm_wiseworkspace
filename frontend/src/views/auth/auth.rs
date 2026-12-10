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
use crate::routes::Route;

const OTP_LEN: usize = 6;
const RESEND_SECONDS: u32 = 60;
/// TEMP: skip the auth API until the backend has forgot-password / verify-otp.
/// Set to false once those endpoints exist.
const MOCK_AUTH_BACKEND: bool = true;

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

const RESET_EMAIL_KEY: &str = "wise.reset_email";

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

/// Keep the real email in this tab only (cleared when the tab closes).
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

// =====================================================================
// Login
// =====================================================================
#[component]
pub fn AuthUI() -> Element {
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut show_password = use_signal(|| false);
    let mut loading = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if loading() {
            return;
        }

        let email_val = email().trim().to_string();
        let password_val = password();

        if email_val.is_empty() || password_val.is_empty() {
            error.set(Some("Please enter your email and password.".into()));
            return;
        }

        if !is_valid_email(&email_val) {
            error.set(Some("Please enter a valid email address.".into()));
            return;
        }

        error.set(None);
        loading.set(true);

        spawn(async move {
            let res = reqwest::Client::new()
                .post(api_url("/api/auth/login"))
                .json(&json!({ "email": email_val, "password": password_val }))
                .send()
                .await;

            match res {
                Ok(r) if r.status().is_success() => {
                    // TODO: store the session/token, then redirect once the route exists:
                    // navigator().push(Route::Dashboard {});
                }
                Ok(r) if r.status() == 401 => {
                    error.set(Some("Invalid email or password.".into()));
                }
                Ok(r) => error.set(Some(format!("Login failed ({}).", r.status()))),
                Err(_) => error.set(Some("Can't reach the server. Please try again.".into())),
            }

            loading.set(false);
        });
    };

    rsx! {
        h1 {
            "Welcome to"
            br {}
            "{APP_NAME}"
        }
        p { class: "auth-subtitle", "Sign in with your work email to pick up where you left off." }

        // novalidate: turn off the browser's own popups, our error box handles it
        form { novalidate: true, onsubmit: on_submit,
            if let Some(msg) = error() {
                div { class: "auth-error", role: "alert", "{msg}" }
            }

            div { class: "auth-field",
                label { r#for: "email", "Email" }
                input {
                    id: "email",
                    r#type: "email",
                    autocomplete: "email",
                    placeholder: "you@company.com",
                    value: "{email}",
                    disabled: loading(),
                    oninput: move |e| email.set(e.value()),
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
                        oninput: move |e| password.set(e.value()),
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
            // TODO: open the request-access page once its route exists
            SecondaryButton { class: "auth-request", onclick: move |_| {}, "Request access" }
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
    let mut error = use_signal(|| None::<String>);

    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if loading() {
            return;
        }

        let email_val = email().trim().to_string();
        if email_val.is_empty() {
            error.set(Some("Please enter your email.".into()));
            return;
        }

        if !is_valid_email(&email_val) {
            error.set(Some("Please enter a valid email address.".into()));
            return;
        }

        if MOCK_AUTH_BACKEND {
            remember_reset_email(&email_val);
            nav.push(Route::ConfirmOTP {
                token: email_hash(&email_val),
            });
            return;
        }

        error.set(None);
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
                    });
                    return;
                }
                Ok(r) => error.set(Some(format!("Request failed ({}).", r.status()))),
                Err(_) => error.set(Some("Can't reach the server. Please try again.".into())),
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
            if let Some(msg) = error() {
                div { class: "auth-error", role: "alert", "{msg}" }
            }

            div { class: "auth-field",
                label { r#for: "email", "Email" }
                input {
                    id: "email",
                    r#type: "email",
                    autocomplete: "email",
                    placeholder: "you@company.com",
                    value: "{email}",
                    disabled: loading(),
                    oninput: move |e| email.set(e.value()),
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
pub fn ConfirmOTP(token: String) -> Element {
    let email = reset_email_for(&token).unwrap_or_default();
    let mut digits = use_signal(|| vec![String::new(); OTP_LEN]);
    let mut inputs = use_signal(|| vec![None::<Rc<MountedData>>; OTP_LEN]);
    let mut loading = use_signal(|| false);
    let mut resending = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut notice = use_signal(|| None::<String>);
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
    let on_submit = move |evt: FormEvent| {
        evt.prevent_default();
        if loading() {
            return;
        }

        let code: String = digits.read().concat();
        if code.len() < OTP_LEN {
            error.set(Some("Please enter the 6-digit code.".into()));
            return;
        }

        error.set(None);
        notice.set(None);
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
                    // TODO: go to the reset-password page once its route exists:
                    // navigator().push(Route::ResetPassword { email: email_val });
                    notice.set(Some("Code confirmed.".into()));
                }
                Ok(r) if matches!(r.status().as_u16(), 400 | 401 | 422) => {
                    error.set(Some("That code is incorrect or has expired.".into()));
                    digits.set(vec![String::new(); OTP_LEN]);
                    focus(0);
                }
                Ok(r) if r.status().as_u16() == 429 => {
                    error.set(Some(
                        "Too many attempts. Please wait a moment and try again.".into(),
                    ));
                }
                Ok(r) => error.set(Some(format!("Verification failed ({}).", r.status()))),
                Err(_) => error.set(Some("Can't reach the server. Please try again.".into())),
            }

            loading.set(false);
        });
    };

    let resend_email = email.clone();
    let on_resend = move |_| {
        if resending() || cooldown() > 0 {
            return;
        }
        if MOCK_AUTH_BACKEND {
            error.set(None);
            notice.set(Some("We sent you a new code (mock).".into()));
            cooldown.set(RESEND_SECONDS);
            return;
        }

        error.set(None);
        notice.set(None);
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
                    notice.set(Some("We sent you a new code.".into()));
                    cooldown.set(RESEND_SECONDS);
                }
                Ok(r) => error.set(Some(format!("Couldn't resend the code ({}).", r.status()))),
                Err(_) => error.set(Some("Can't reach the server. Please try again.".into())),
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
            if let Some(msg) = error() {
                div { class: "auth-error", role: "alert", "{msg}" }
            }
            if let Some(msg) = notice() {
                div { class: "auth-info", role: "status", "{msg}" }
            }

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
                                error.set(None);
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
