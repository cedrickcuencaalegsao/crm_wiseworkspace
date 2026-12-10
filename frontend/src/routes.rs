use dioxus::prelude::*;

use crate::components::layout::{ErrorLayout, NotFound, PublicLayout};
use crate::views::auth::{AuthUI, ForgetPassword};

#[derive(Routable, PartialEq, Clone, Debug)]
#[rustfmt::skip]
#[allow(unreachable_code)]
pub enum Route {
    // Public pages: login, forgot password, anything that doesn't need a session.
    #[layout(PublicLayout)]
        #[route("/")]
        AuthUI {},

        #[route("/forgot-password")]
        ForgetPassword {},
    #[end_layout]

    // Catch-all 404. Keep this last.
    #[layout(ErrorLayout)]
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}
