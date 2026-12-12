use dioxus::prelude::*;

/// Up to two initials from a name: "Maria Santos" -> "MS", "Cher" -> "C".
fn initials(name: &str) -> String {
    let mut out: String = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(c) = word.chars().next() {
            out.extend(c.to_uppercase());
        }
    }
    out
}

/// Tint class from the position in a list, so neighbours get different colors.
fn tint_class(index: usize) -> &'static str {
    match index % 4 {
        0 => "avatar-blue",
        1 => "avatar-purple",
        2 => "avatar-orange",
        _ => "avatar-teal",
    }
}

/// A round badge with a person's initials. It is decorative (the name is always
/// written next to it), so it is hidden from screen readers.
///
/// `index` only picks the tint. Styles are in design.css (.avatar).
#[component]
pub fn Avatar(
    name: String,
    #[props(default)] index: usize,
    /// Bigger size (40px instead of 32px).
    #[props(default)]
    large: bool,
) -> Element {
    let size: &str = if large { "avatar avatar-lg" } else { "avatar" };
    rsx! {
        span { class: "{size} {tint_class(index)}", "aria-hidden": "true", "{initials(&name)}" }
    }
}
