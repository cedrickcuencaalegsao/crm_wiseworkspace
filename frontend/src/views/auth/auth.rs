use dioxus::prelude::*;
use serde_json::json;
use shared::APP_NAME;

use crate::api_url;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::hyperlink::Hyperlink;
use crate::components::icons::{self, Icon};
use crate::routes::Route;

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

#[component]
pub fn ForgetPassword() -> Element {
    let mut email = use_signal(String::new);
    let mut loading = use_signal(|| false);
    let mut sent = use_signal(|| false);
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

        error.set(None);
        loading.set(true);

        spawn(async move {
            let res = reqwest::Client::new()
                .post(api_url("/api/auth/forgot-password"))
                .json(&json!({ "email": email_val }))
                .send()
                .await;

            match res {
                // Same message whether or not the account exists, so the form
                // can't be used to check which emails are registered.
                Ok(r) if r.status().is_success() => sent.set(true),
                Ok(r) => error.set(Some(format!("Request failed ({}).", r.status()))),
                Err(_) => error.set(Some("Can't reach the server. Please try again.".into())),
            }

            loading.set(false);
        });
    };

    rsx! {
        h1 { "Forgot password" }

        if sent() {
            p { class: "auth-success",
                "If an account exists for {email}, we've sent a link to reset your password."
            }
            div { class: "auth-link-row",
                Hyperlink { to: Route::AuthUI {}, "Back to login" }
            }
        } else {
            p { class: "auth-subtitle",
                "Enter your email and we'll send you a link to reset your password."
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

                PrimaryButton {
                    kind: "submit",
                    disabled: loading(),
                    class: "auth-action",
                    if loading() {
                        "Sending..."
                    } else {
                        "Send reset link"
                    }
                }
            }

            div { class: "auth-link-row",
                Hyperlink { to: Route::AuthUI {}, "Back to login" }
            }
        }
    }
}