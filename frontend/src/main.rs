use dioxus::prelude::*;

fn main() {
    launch(App);
}

fn api_url(path: &str) -> String {
    let origin = web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_default();
    format!("{origin}{path}")
}

#[component]
fn App() -> Element {
    let msg = use_resource(|| async {
        let res = reqwest::get(api_url("/api/hello")).await?;
        res.text().await
    });

    rsx! {
        h1 { "CRM" }
        match &*msg.read_unchecked() {
            Some(Ok(text)) => rsx! { p { "Backend says: {text}" } },
            Some(Err(e)) => rsx! { p { "Error: {e}" } },
            None => rsx! { p { "Loading..." } },
        }
    }
}