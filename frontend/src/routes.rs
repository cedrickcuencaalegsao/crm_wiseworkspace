// The Routable derive generates a fallback step after the catch-all 404 route
// that can never run; this silences that warning for this file only.
#![allow(unreachable_code)]

use dioxus::prelude::*;

use crate::components::layout::{ErrorLayout, NotFound, PublicLayout};
use crate::views::auth::{AuthUI, ConfirmOTP, ForgetPassword, RequestAccess, ResetPassword};

#[derive(Routable, PartialEq, Clone, Debug)]
#[rustfmt::skip]
pub enum Route {
    // Public pages: login, forgot password, anything that doesn't need a session.
    #[layout(PublicLayout)]
        #[route("/")]
        AuthUI {},

        #[route("/request-access")]
        RequestAccess {},

        #[route("/forgot-password")]
        ForgetPassword {},

        #[route("/confirm-otp?:token")]
        ConfirmOTP { token: String },

        #[route("/reset-password?:token")]
        ResetPassword { token: String },
    #[end_layout]

    // Catch-all 404. Keep this last.
    #[layout(ErrorLayout)]
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}