use dioxus::prelude::*;

// ===================== stylesheet (the only CSS file, used by every component)
pub const DESIGN_CSS: Asset = asset!("/assets/design.css");

// ===================== images
pub const OWLY: Asset = asset!("/assets/images/owly.png");
pub const COMPANY_LOGO: Asset = asset!("/assets/images/company_logo.png");
#[allow(dead_code)]
pub const COMPANY_LOGO_BLUE: Asset = asset!("/assets/images/company_logo_blue.png");
pub const FAVICON: Asset = OWLY;

// ===================== fonts (Inter 18pt = optical size for normal text)
pub const INTER_REGULAR: Asset = asset!("/assets/fonts/Inter_18pt-Regular.ttf");
pub const INTER_MEDIUM: Asset = asset!("/assets/fonts/Inter_18pt-Medium.ttf");
pub const INTER_SEMIBOLD: Asset = asset!("/assets/fonts/Inter_18pt-SemiBold.ttf");
pub const INTER_BOLD: Asset = asset!("/assets/fonts/Inter_18pt-Bold.ttf");
pub const INTER_BOLD_ITALIC: Asset = asset!("/assets/fonts/Inter_18pt-BoldItalic.ttf");
