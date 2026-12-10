use dioxus::prelude::*;

// ===================== stylesheet (the only CSS file, used by every component)
pub const DESIGN_CSS: Asset = asset!("/assets/design.css");

// ===================== icons and images
pub const OWLY: Asset = asset!("/assets/icons/owly.png");
pub const BRAND: Asset = asset!("/assets/images/Brand.png");
pub const FAVICON: Asset = OWLY;

// ===================== fonts (Inter 18pt = optical size for normal text)
pub const INTER_REGULAR: Asset = asset!("/assets/fonts/Inter_18pt-Regular.ttf");
pub const INTER_MEDIUM: Asset = asset!("/assets/fonts/Inter_18pt-Medium.ttf");
pub const INTER_SEMIBOLD: Asset = asset!("/assets/fonts/Inter_18pt-SemiBold.ttf");
pub const INTER_BOLD: Asset = asset!("/assets/fonts/Inter_18pt-Bold.ttf");
pub const INTER_BOLD_ITALIC: Asset = asset!("/assets/fonts/Inter_18pt-BoldItalic.ttf");