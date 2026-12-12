use dioxus::prelude::*;

/// Which way a `ScrollArea` scrolls.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ScrollAxis {
    /// Up and down only.
    #[default]
    Vertical,
    /// Sideways only.
    Horizontal,
    /// Both ways.
    Both,
}

impl ScrollAxis {
    /// Modifier class for the axis.
    fn class(self) -> &'static str {
        match self {
            ScrollAxis::Vertical => "scroll-area-y",
            ScrollAxis::Horizontal => "scroll-area-x",
            ScrollAxis::Both => "scroll-area-both",
        }
    }
}

/// Scrollbar color, picked by the surface behind it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ScrollTone {
    /// Dark thumb, for white and light gray surfaces.
    #[default]
    Light,
    /// Light thumb, for the navy sidebar.
    Dark,
}

impl ScrollTone {
    /// Modifier class for the tone. `Light` is the base look, so it has none.
    fn class(self) -> Option<&'static str> {
        match self {
            ScrollTone::Light => None,
            ScrollTone::Dark => Some("scroll-area-dark"),
        }
    }
}

/// A box that scrolls its children with the app's thin scrollbar. Use it anywhere
/// content can overflow, instead of writing `overflow: auto` in CSS.
///
/// The scrollbar is the browser's own (so wheel, touch and keyboard scrolling all
/// work), restyled to a thin rounded thumb. `class` adds the caller's layout class
/// (size, padding, flex), e.g. "shell-nav".
///
/// Styles are in design.css (.scroll-area).
#[component]
pub fn ScrollArea(
    children: Element,
    #[props(default)] axis: ScrollAxis,
    #[props(default)] tone: ScrollTone,
    #[props(default)] class: String,
    /// ARIA role, e.g. "region", "navigation" or "main".
    #[props(default)]
    role: Option<String>,
    /// aria-label for the scrolling region.
    #[props(default)]
    label: Option<String>,
    /// Adds tabindex="0" so keyboard users can focus the box and scroll it.
    #[props(default)]
    focusable: bool,
) -> Element {
    let mut classes: String = format!("scroll-area {}", axis.class());
    if let Some(tone_class) = tone.class() {
        classes.push(' ');
        classes.push_str(tone_class);
    }
    if !class.is_empty() {
        classes.push(' ');
        classes.push_str(&class);
    }

    rsx! {
        div {
            class: "{classes}",
            role,
            "aria-label": label,
            tabindex: if focusable { "0" },
            {children}
        }
    }
}
