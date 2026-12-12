use dioxus::prelude::*;

use crate::assets::OWLY;

/// How Owly's speech bubble looks. Colors live in design.css (.owly-info/.owly-success/.owly-error).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OwlyTone {
    /// Neutral blue: greetings and hints.
    Info,
    /// Green: something worked.
    Success,
    /// Red: something went wrong.
    Error,
}

impl OwlyTone {
    fn class(self) -> &'static str {
        match self {
            OwlyTone::Info => "owly-info",
            OwlyTone::Success => "owly-success",
            OwlyTone::Error => "owly-error",
        }
    }
}

/// One thing Owly is saying right now. `id` is new for every message, so the
/// bubble pops again even when the same text is repeated.
#[derive(Clone, PartialEq, Debug)]
pub struct OwlyMessage {
    pub id: u64,
    pub tone: OwlyTone,
    pub text: String,
}

/// Handle to Owly's bubble. `PublicLayout` provides it; pages get it with `use_owly()`.
///
/// ```ignore
/// let owly = use_owly();
/// owly.error("Please enter your email.");
/// owly.success("All done!");
/// owly.clear(); // back to the page's default greeting
/// ```
#[derive(Clone, Copy)]
pub struct Owly {
    message: Signal<Option<OwlyMessage>>,
    next_id: Signal<u64>,
}

impl Owly {
    /// What Owly is saying instead of the default greeting, if anything.
    pub fn message(&self) -> Option<OwlyMessage> {
        self.message.read().clone()
    }

    fn put(&self, tone: OwlyTone, text: impl Into<String>) {
        let mut message = self.message;
        let mut next_id = self.next_id;
        let id = *next_id.peek() + 1;
        next_id.set(id);
        message.set(Some(OwlyMessage {
            id,
            tone,
            text: text.into(),
        }));
    }

    /// Neutral message (blue bubble).
    pub fn say(&self, text: impl Into<String>) {
        self.put(OwlyTone::Info, text);
    }

    /// Good news (green bubble).
    pub fn success(&self, text: impl Into<String>) {
        self.put(OwlyTone::Success, text);
    }

    /// Bad news (red bubble).
    pub fn error(&self, text: impl Into<String>) {
        self.put(OwlyTone::Error, text);
    }

    /// Go back to the default greeting of the current page.
    pub fn clear(&self) {
        let mut message = self.message;
        if message.peek().is_some() {
            message.set(None);
        }
    }

    /// Clear Owly only if he is showing an error, e.g. once the user starts fixing the input.
    pub fn clear_error(&self) {
        let showing_error = matches!(
            self.message.peek().as_ref(),
            Some(m) if m.tone == OwlyTone::Error
        );
        if showing_error {
            self.clear();
        }
    }
}

/// Create Owly's state and share it with every page below. Call once, in `PublicLayout`.
pub fn use_owly_provider() -> Owly {
    use_context_provider(|| Owly {
        message: Signal::new(None),
        next_id: Signal::new(0),
    })
}

/// Get Owly from a page rendered inside `PublicLayout`.
pub fn use_owly() -> Owly {
    use_context::<Owly>()
}

/// Owly and his speech bubble. Shows the current message, or `greeting` when there is none.
#[component]
pub fn OwlyChat(greeting: &'static str) -> Element {
    let owly = use_owly();

    let (key, tone, text) = match owly.message() {
        Some(m) => (format!("message-{}", m.id), m.tone, m.text),
        None => (
            format!("greeting-{greeting}"),
            OwlyTone::Info,
            greeting.to_string(),
        ),
    };

    let is_error = tone == OwlyTone::Error;
    let bubble = (key, tone, text);

    rsx! {
        div { class: "auth-greeting",
            img {
                class: "auth-greeting-owl",
                src: OWLY,
                alt: "Owly, the Wise mascot",
            }

            // A one-item loop on purpose: Dioxus only compares keys inside lists, and a new key
            // is what makes the bubble pop again for every new message.
            for (key , tone , text) in [bubble] {
                p {
                    key: "{key}",
                    class: "auth-greeting-bubble {tone.class()}",
                    role: if is_error { "alert" } else { "status" },
                    "aria-live": if is_error { "assertive" } else { "polite" },
                    "{text}"
                }
            }
        }
    }
}
