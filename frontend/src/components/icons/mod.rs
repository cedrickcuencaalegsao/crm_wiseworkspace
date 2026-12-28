#![allow(dead_code)]
use dioxus::prelude::*;

/// Renders a Lucide SVG inline so it follows CSS `color`.
/// Usage: `Icon { svg: icons::EYE, size: 18 }`
#[component]
pub fn Icon(
    svg: &'static str,
    #[props(default = 20)] size: u32,
    #[props(default)] class: String,
) -> Element {
    rsx! {
        span {
            class: "icon {class}",
            style: "--icon-size: {size}px",
            "aria-hidden": "true",
            dangerous_inner_html: svg,
        }
    }
}

pub const UPLOAD: &str = include_str!("../../../assets/icons/upload.svg");

pub const WALLET: &str = include_str!("../../../assets/icons/wallet.svg");
pub const LANDMARK: &str = include_str!("../../../assets/icons/landmark.svg");
pub const SMARTPHONE: &str = include_str!("../../../assets/icons/smartphone.svg");
pub const BANKNOTE: &str = include_str!("../../../assets/icons/banknote.svg");

// ---- Icons added by `make add-icon` (don't edit below by hand) ----
pub const EYE: &str = include_str!("../../../assets/icons/eye.svg");
pub const EYE_OFF: &str = include_str!("../../../assets/icons/eye-off.svg");
pub const LAYOUT_DASHBOARD: &str = include_str!("../../../assets/icons/layout-dashboard.svg");
pub const INBOX: &str = include_str!("../../../assets/icons/inbox.svg");
pub const USERS: &str = include_str!("../../../assets/icons/users.svg");
pub const CALENDAR: &str = include_str!("../../../assets/icons/calendar.svg");
pub const FILE_TEXT: &str = include_str!("../../../assets/icons/file-text.svg");
pub const CHART_COLUMN: &str = include_str!("../../../assets/icons/chart-column.svg");
pub const SETTINGS: &str = include_str!("../../../assets/icons/settings.svg");
pub const CHEVRON_DOWN: &str = include_str!("../../../assets/icons/chevron-down.svg");
pub const SEARCH: &str = include_str!("../../../assets/icons/search.svg");
pub const BELL: &str = include_str!("../../../assets/icons/bell.svg");
pub const MESSAGE_SQUARE: &str = include_str!("../../../assets/icons/message-square.svg");
pub const CIRCLE_HELP: &str = include_str!("../../../assets/icons/circle-help.svg");
pub const MENU: &str = include_str!("../../../assets/icons/menu.svg");
pub const X: &str = include_str!("../../../assets/icons/x.svg");
pub const BRIEFCASE: &str = include_str!("../../../assets/icons/briefcase.svg");
pub const BUILDING_2: &str = include_str!("../../../assets/icons/building-2.svg");
pub const FOLDER: &str = include_str!("../../../assets/icons/folder.svg");
pub const ELLIPSIS_VERTICAL: &str = include_str!("../../../assets/icons/ellipsis-vertical.svg");
pub const TRENDING_UP: &str = include_str!("../../../assets/icons/trending-up.svg");
pub const TRENDING_DOWN: &str = include_str!("../../../assets/icons/trending-down.svg");
pub const BADGE_CHECK: &str = include_str!("../../../assets/icons/badge-check.svg");
pub const MEGAPHONE: &str = include_str!("../../../assets/icons/megaphone.svg");
pub const ACTIVITY: &str = include_str!("../../../assets/icons/activity.svg");
pub const SLIDERS_HORIZONTAL: &str = include_str!("../../../assets/icons/sliders-horizontal.svg");
pub const GAUGE: &str = include_str!("../../../assets/icons/gauge.svg");
pub const TIMER: &str = include_str!("../../../assets/icons/timer.svg");
pub const CIRCLE_ALERT: &str = include_str!("../../../assets/icons/circle-alert.svg");
pub const REFRESH_CW: &str = include_str!("../../../assets/icons/refresh-cw.svg");
pub const USER: &str = include_str!("../../../assets/icons/user.svg");
pub const LOG_OUT: &str = include_str!("../../../assets/icons/log-out.svg");
pub const PLUS: &str = include_str!("../../../assets/icons/plus.svg");
pub const SHEET: &str = include_str!("../../../assets/icons/sheet.svg");
pub const FILE_SPREADSHEET: &str = include_str!("../../../assets/icons/file-spreadsheet.svg");
pub const PERSON_WALKING: &str = include_str!("../../../assets/icons/person-walking.svg");
pub const LOCATE_FIXED: &str = include_str!("../../../assets/icons/locate-fixed.svg");
pub const MAP_PIN: &str = include_str!("../../../assets/icons/map-pin.svg");
pub const CHECK: &str = include_str!("../../../assets/icons/check.svg");
pub const CHEVRON_LEFT: &str = include_str!("../../../assets/icons/chevron-left.svg");
pub const CHEVRON_RIGHT: &str = include_str!("../../../assets/icons/chevron-right.svg");
pub const PENCIL: &str = include_str!("../../../assets/icons/pencil.svg");
pub const PHONE: &str = include_str!("../../../assets/icons/phone.svg");
pub const UNLINK: &str = include_str!("../../../assets/icons/unlink.svg");
pub const GRADUATION_CAP: &str = include_str!("../../../assets/icons/graduation-cap.svg");
pub const SHIELD_CHECK: &str = include_str!("../../../assets/icons/shield-check.svg");
pub const FILE_UP: &str = include_str!("../../../assets/icons/file-up.svg");
pub const FILE_CHECK: &str = include_str!("../../../assets/icons/file-check.svg");
pub const FILE_SIGNATURE: &str = include_str!("../../../assets/icons/file-signature.svg");
pub const CREDIT_CARD: &str = include_str!("../../../assets/icons/credit-card.svg");
pub const RECEIPT: &str = include_str!("../../../assets/icons/receipt.svg");
pub const CLOCK: &str = include_str!("../../../assets/icons/clock.svg");
pub const HISTORY: &str = include_str!("../../../assets/icons/history.svg");
