#![allow(dead_code)]
use std::cell::Cell;
use std::rc::Rc;

use dioxus::prelude::*;
use futures::channel::oneshot;
use gloo_timers::future::TimeoutFuture;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;

use super::buttons::SecondaryButton;
use super::icons::{self, Icon};
use super::portal_form::TextField;

/// Map pin: latitude and longitude.
pub type Pin = (f64, f64);

const TILE: f64 = 256.0;
const MAP_ZOOM: u32 = 15;
/// Cebu City, shown until a pin or detection moves the map.
const DEFAULT_CENTER: Pin = (10.3157, 123.8854);
const SUGGEST_DELAY_MS: u32 = 600;
const SUGGEST_MIN_CHARS: usize = 3;

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct AddressSuggestion {
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    lat: String,
    #[serde(default)]
    lon: String,
}

impl AddressSuggestion {
    pub fn pin(&self) -> Option<Pin> {
        Some((self.lat.parse().ok()?, self.lon.parse().ok()?))
    }
}

#[derive(serde::Deserialize)]
struct ReverseResult {
    #[serde(default)]
    display_name: String,
}

/// Looks up addresses that match what was typed (OpenStreetMap Nominatim).
pub async fn search_addresses(query: &str) -> Result<Vec<AddressSuggestion>, String> {
    let url = format!(
        "https://nominatim.openstreetmap.org/search?format=jsonv2&addressdetails=0&limit=5&q={}",
        encode(query)
    );
    reqwest::Client::new()
        .get(url)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json::<Vec<AddressSuggestion>>()
        .await
        .map_err(|error| error.to_string())
}

/// Turns a map pin into a street address (OpenStreetMap Nominatim).
pub async fn reverse_address(pin: Pin) -> Result<String, String> {
    let url = format!(
        "https://nominatim.openstreetmap.org/reverse?format=jsonv2&lat={}&lon={}",
        pin.0, pin.1
    );
    let found = reqwest::Client::new()
        .get(url)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json::<ReverseResult>()
        .await
        .map_err(|error| error.to_string())?;
    Ok(found.display_name)
}

fn encode(value: &str) -> String {
    js_sys::encode_uri_component(value)
        .as_string()
        .unwrap_or_default()
}

/// Reads the browser location once.
async fn current_position() -> Result<Pin, String> {
    let geolocation = web_sys::window()
        .ok_or_else(|| "Location is not available in this browser.".to_owned())?
        .navigator()
        .geolocation()
        .map_err(|_| "Location is not available in this browser.".to_owned())?;
    let (sender, receiver) = oneshot::channel::<Result<Pin, String>>();
    let sender = Rc::new(Cell::new(Some(sender)));
    let ok_sender = sender.clone();
    let on_ok = Closure::once(move |position: web_sys::Position| {
        if let Some(sender) = ok_sender.take() {
            let coords = position.coords();
            let _ = sender.send(Ok((coords.latitude(), coords.longitude())));
        }
    });
    let on_err = Closure::once(move |error: web_sys::PositionError| {
        if let Some(sender) = sender.take() {
            let message = if error.code() == web_sys::PositionError::PERMISSION_DENIED {
                "Location access was denied. Allow it in the browser, or pin the address on the map."
            } else {
                "Could not detect the location. Pin the address on the map instead."
            };
            let _ = sender.send(Err(message.to_owned()));
        }
    });
    let options = web_sys::PositionOptions::new();
    options.set_enable_high_accuracy(true);
    options.set_timeout(15_000);
    options.set_maximum_age(60_000);
    geolocation
        .get_current_position_with_error_callback_and_options(
            on_ok.as_ref().unchecked_ref(),
            Some(on_err.as_ref().unchecked_ref()),
            &options,
        )
        .map_err(|_| "Could not detect the location.".to_owned())?;
    let result = receiver
        .await
        .unwrap_or_else(|_| Err("Could not detect the location.".to_owned()));
    drop(on_ok);
    drop(on_err);
    result
}

// ---------------------------------------------------------------- map math

/// World pixel coordinates of a pin at `zoom` (Web Mercator, 256px tiles).
fn project(pin: Pin, zoom: u32) -> (f64, f64) {
    let scale = TILE * f64::from(1u32 << zoom);
    let lat = pin.0.clamp(-85.05, 85.05).to_radians();
    let x = (pin.1 + 180.0) / 360.0 * scale;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0 * scale;
    (x, y)
}

fn unproject(x: f64, y: f64, zoom: u32) -> Pin {
    let scale = TILE * f64::from(1u32 << zoom);
    let lng = x / scale * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * y / scale))
        .sinh()
        .atan()
        .to_degrees();
    (lat, lng)
}

fn google_maps_url(pin: Option<Pin>, address: &str) -> String {
    match pin {
        Some((lat, lng)) => {
            format!("https://www.google.com/maps/search/?api=1&query={lat:.6},{lng:.6}")
        }
        None if !address.trim().is_empty() => format!(
            "https://www.google.com/maps/search/?api=1&query={}",
            encode(address.trim())
        ),
        None => "https://www.google.com/maps".to_owned(),
    }
}

fn open_tab(url: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.open_with_url_and_target_and_features(url, "_blank", "noopener");
    }
}

/// Home address input with suggestions, "Detect my location" and a map to pin the address.
#[component]
pub fn AddressField(
    value: String,
    pin: Option<Pin>,
    on_change: EventHandler<(String, Option<Pin>)>,
) -> Element {
    let mut suggestions = use_signal(Vec::<AddressSuggestion>::new);
    let mut show_map = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut status = use_signal(String::new);
    // Center of the map view. Starts on Cebu City until a pin or detection moves it.
    let mut center = use_signal(|| None::<Pin>);
    let typed = use_hook(|| Rc::new(Cell::new(0u32)));

    let current = value.clone();
    let view_center = center().or(pin).unwrap_or(DEFAULT_CENTER);
    let maps_url = google_maps_url(pin, &value);

    rsx! {
        div { class: "portal-span-2 address-field",
            TextField {
                label: "Home address".to_owned(),
                value: value.clone(),
                placeholder: "House no., street, barangay, city".to_owned(),
                on_input: {
                    let typed = typed.clone();
                    move |text: String| {
                        // Typing a new address drops the old pin.
                        on_change.call((text.clone(), None));
                        let ticket = typed.get().wrapping_add(1);
                        typed.set(ticket);
                        let typed = typed.clone();
                        spawn(async move {
                            if text.trim().chars().count() < SUGGEST_MIN_CHARS {
                                suggestions.set(Vec::new());
                                return;
                            }
                            TimeoutFuture::new(SUGGEST_DELAY_MS).await;
                            if typed.get() != ticket {
                                return;
                            }
                            if let Ok(found) = search_addresses(text.trim()).await {
                                if typed.get() == ticket {
                                    suggestions.set(found);
                                }
                            }
                        });
                    }
                },
            }
            if !suggestions().is_empty() {
                ul { class: "address-suggestions",
                    for (index , item) in suggestions().into_iter().enumerate() {
                        li { key: "{index}",
                            button {
                                class: "card-link address-suggestion",
                                r#type: "button",
                                onclick: move |_| {
                                    on_change.call((item.display_name.clone(), item.pin()));
                                    if let Some(found) = item.pin() {
                                        center.set(Some(found));
                                    }
                                    suggestions.set(Vec::new());
                                },
                                "{item.display_name}"
                            }
                        }
                    }
                }
            }
            div { class: "address-actions",
                SecondaryButton {
                    disabled: busy(),
                    onclick: {
                        move |_| {
                            if busy() {
                                return;
                            }
                            busy.set(true);
                            status.set("Detecting your location...".to_owned());
                            spawn(async move {
                                match current_position().await {
                                    Ok(found) => {
                                        center.set(Some(found));
                                        let address = reverse_address(found).await.unwrap_or_default();
                                        let address = if address.trim().is_empty() {
                                            format!("{:.6}, {:.6}", found.0, found.1)
                                        } else {
                                            address
                                        };
                                        on_change.call((address, Some(found)));
                                        suggestions.set(Vec::new());
                                        status
                                            .set(
                                                "Location detected. Adjust the pin on the map if needed."
                                                    .to_owned(),
                                            );
                                    }
                                    Err(message) => status.set(message),
                                }
                                busy.set(false);
                            });
                        }
                    },
                    Icon { svg: icons::LOCATE_FIXED, size: 16 }
                    if busy() {
                        "Detecting..."
                    } else {
                        "Detect my location"
                    }
                }
                SecondaryButton { onclick: move |_| show_map.toggle(),
                    Icon { svg: icons::MAP_PIN, size: 16 }
                    if show_map() {
                        "Hide map"
                    } else {
                        "Pin on map"
                    }
                }
                button {
                    class: "card-link address-google",
                    r#type: "button",
                    onclick: move |_| open_tab(&maps_url),
                    "Open in Google Maps"
                }
            }
            if !status().is_empty() {
                p { class: "page-sub", "{status}" }
            }
            if let Some((lat, lng)) = pin {
                p { class: "page-sub", "Pin: {lat:.6}, {lng:.6}" }
            }
            if show_map() {
                PinMap {
                    center: view_center,
                    pin,
                    on_pick: {
                        let current = current.clone();
                        move |picked: Pin| {
                            // Keep a typed address; fill it from the pin only when empty.
                            let typed_address = current.clone();
                            on_change.call((typed_address.clone(), Some(picked)));
                            status.set("Pin set.".to_owned());
                            if typed_address.trim().is_empty() {
                                spawn(async move {
                                    if let Ok(address) = reverse_address(picked).await {
                                        if !address.trim().is_empty() {
                                            on_change.call((address, Some(picked)));
                                        }
                                    }
                                });
                            }
                        }
                    },
                    on_center: move |next: Pin| center.set(Some(next)),
                }
            }
        }
    }
}

/// Small OpenStreetMap view. Clicking the map drops the pin there.
#[component]
fn PinMap(
    center: Pin,
    pin: Option<Pin>,
    on_pick: EventHandler<Pin>,
    on_center: EventHandler<Pin>,
) -> Element {
    let mut size = use_signal(|| (600.0f64, 280.0f64));
    let view = center;
    let (cx, cy) = project(view, MAP_ZOOM);
    let (width, height) = size();
    let left = cx - width / 2.0;
    let top = cy - height / 2.0;
    let count = 1i64 << MAP_ZOOM;

    let mut tiles = Vec::new();
    let first_x = (left / TILE).floor() as i64;
    let last_x = ((left + width) / TILE).floor() as i64;
    let first_y = (top / TILE).floor() as i64;
    let last_y = ((top + height) / TILE).floor() as i64;
    for ty in first_y..=last_y {
        for tx in first_x..=last_x {
            if ty < 0 || ty >= count {
                continue;
            }
            let wrapped_x = tx.rem_euclid(count);
            tiles.push((
                tx,
                ty,
                tx as f64 * TILE - left,
                ty as f64 * TILE - top,
                format!("https://tile.openstreetmap.org/{MAP_ZOOM}/{wrapped_x}/{ty}.png"),
            ));
        }
    }
    let marker = pin.map(|p| {
        let (x, y) = project(p, MAP_ZOOM);
        (x - left, y - top)
    });

    rsx! {
        div {
            class: "pin-map",
            onmounted: move |event: MountedEvent| {
                spawn(async move {
                    if let Ok(rect) = event.get_client_rect().await {
                        if rect.width() > 0.0 && rect.height() > 0.0 {
                            size.set((rect.width(), rect.height()));
                        }
                    }
                });
            },
            onclick: move |event: MouseEvent| {
                let (px, py) = map_point(&event);
                let (width, height) = size();
                let picked = unproject(
                    left + px.clamp(0.0, width),
                    top + py.clamp(0.0, height),
                    MAP_ZOOM,
                );
                on_pick.call(picked);
            },
            for (tx , ty , x , y , url) in tiles {
                img {
                    key: "{tx}-{ty}",
                    class: "pin-map-tile",
                    src: "{url}",
                    alt: "",
                    draggable: "false",
                    style: "left: {x}px; top: {y}px;",
                }
            }
            if let Some((x, y)) = marker {
                span {
                    class: "pin-map-marker",
                    style: "left: {x}px; top: {y}px;",
                    Icon { svg: icons::MAP_PIN, size: 28 }
                }
            }
            div { class: "pin-map-controls",
                for (label , dx , dy) in [("Left", -1.0, 0.0), ("Right", 1.0, 0.0), ("Up", 0.0, -1.0), ("Down", 0.0, 1.0)] {
                    button {
                        key: "{label}",
                        class: "pin-map-move",
                        r#type: "button",
                        aria_label: "Move map {label}",
                        onclick: move |event: MouseEvent| {
                            event.stop_propagation();
                            let (width, _) = size();
                            let step = width / 3.0;
                            on_center.call(unproject(cx + dx * step, cy + dy * step, MAP_ZOOM));
                        },
                        "{label}"
                    }
                }
            }
            span { class: "pin-map-credit", "© OpenStreetMap contributors" }
        }
        p { class: "page-sub", "Click the map to drop the pin." }
    }
}

/// Click position inside the map box, even when the click landed on a tile image.
fn map_point(event: &MouseEvent) -> (f64, f64) {
    use wasm_bindgen::JsCast;
    let client = event.client_coordinates();
    let target = event
        .data()
        .downcast::<web_sys::Event>()
        .and_then(|raw| raw.current_target())
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok());
    match target {
        Some(map) => {
            let rect = map.get_bounding_client_rect();
            (client.x - rect.left(), client.y - rect.top())
        }
        None => {
            let point = event.element_coordinates();
            (point.x, point.y)
        }
    }
}
