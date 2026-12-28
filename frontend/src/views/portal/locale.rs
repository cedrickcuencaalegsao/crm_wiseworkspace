use dioxus::prelude::*;

use crate::hooks::use_auth::use_auth;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PortalLang {
    En,
    Fil,
}

impl PortalLang {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fil => "fil",
        }
    }

    pub fn from_code(raw: Option<&str>) -> Self {
        match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("fil" | "tl" | "filipino" | "tagalog") => Self::Fil,
            _ => Self::En,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PortalDateFormat {
    Locale,
    Iso,
    Dmy,
    Mdy,
}

impl PortalDateFormat {
    #[allow(dead_code)]
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Locale => "locale",
            Self::Iso => "iso",
            Self::Dmy => "dmy",
            Self::Mdy => "mdy",
        }
    }

    pub fn from_code(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "iso" => Self::Iso,
            "dmy" => Self::Dmy,
            "mdy" => Self::Mdy,
            _ => Self::Locale,
        }
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct Copy {
    pub portal: &'static str,
    pub dashboard: &'static str,
    pub updates: &'static str,
    pub proposals: &'static str,
    pub contracts: &'static str,
    pub payments: &'static str,
    pub documents: &'static str,
    pub applications: &'static str,
    pub visa: &'static str,
    pub profile: &'static str,
    pub messages: &'static str,
    pub reminders: &'static str,
    pub sign_out: &'static str,
    pub loading: &'static str,
    pub retry: &'static str,
    pub what_to_do_next: &'static str,
    pub all_caught_up: &'static str,
    pub journey_stages: &'static str,
    pub recent_activity: &'static str,
    pub mark_all_read: &'static str,
    pub mark_read: &'static str,
    pub updates_sub: &'static str,
    pub reminders_sub: &'static str,
    pub documents_sub: &'static str,
    pub applications_sub: &'static str,
    pub visa_sub: &'static str,
    pub payments_sub: &'static str,
    pub proposals_sub: &'static str,
    pub contracts_sub: &'static str,
    pub profile_sub: &'static str,
    pub messages_sub: &'static str,
    pub upload_document: &'static str,
    pub reupload: &'static str,
    pub download: &'static str,
    pub rejection_reason: &'static str,
    pub pay_online_stripe: &'static str,
    pub view_receipt: &'static str,
    pub confirm_proposal: &'static str,
    pub request_revision: &'static str,
    pub post_comment: &'static str,
    pub sign_contract: &'static str,
    pub send: &'static str,
    pub save_preferences: &'static str,
    pub preferences_saved: &'static str,
    pub appointments: &'static str,
    pub group_case: &'static str,
    pub group_billing: &'static str,
    pub group_communication: &'static str,
    pub group_account: &'static str,
    pub more: &'static str,
    pub close: &'static str,
    pub language: &'static str,
    pub active_applications: &'static str,
    pub active_visa_files: &'static str,
    pub admission_officer: &'static str,
    pub all_caught_up_title: &'static str,
    pub assigned_team: &'static str,
    pub branch: &'static str,
    pub case_history: &'static str,
    pub case_officer: &'static str,
    pub co_applicants: &'static str,
    pub consultant: &'static str,
    pub created: &'static str,
    pub currency: &'static str,
    pub dashboard_error_title: &'static str,
    pub date_format: &'static str,
    pub date_of_birth: &'static str,
    pub destination: &'static str,
    pub email: &'static str,
    pub engagements: &'static str,
    pub folio: &'static str,
    pub full_name: &'static str,
    pub invoice: &'static str,
    pub message_consultant: &'static str,
    pub nationality: &'static str,
    pub needs_reupload: &'static str,
    pub no_activity_text: &'static str,
    pub no_activity_title: &'static str,
    pub no_contracts: &'static str,
    pub no_contracts_hint: &'static str,
    pub no_documents: &'static str,
    pub no_documents_hint: &'static str,
    pub no_engagements: &'static str,
    pub no_engagements_hint: &'static str,
    pub no_payments: &'static str,
    pub no_payments_hint: &'static str,
    pub no_proposals: &'static str,
    pub no_proposals_hint: &'static str,
    pub not_assigned: &'static str,
    pub of: &'static str,
    pub open_invoices: &'static str,
    pub opened: &'static str,
    pub personal_information: &'static str,
    pub phone: &'static str,
    pub phone_number: &'static str,
    pub phone_region: &'static str,
    pub preferences: &'static str,
    pub processing_officer: &'static str,
    pub profile_error_hint: &'static str,
    pub profile_error_title: &'static str,
    pub residence: &'static str,
    pub saving: &'static str,
    pub signed: &'static str,
    pub step: &'static str,
    pub step_completed: &'static str,
    pub step_current: &'static str,
    pub step_upcoming: &'static str,
    pub timezone: &'static str,
    pub under_review: &'static str,
    pub unread_updates: &'static str,
    pub upload_document_tc: &'static str,
    pub uploaded: &'static str,
    pub view_updates: &'static str,
    pub lead_details: &'static str,
    pub source: &'static str,
    pub interest_program: &'static str,
    pub partner: &'static str,
    pub home_address: &'static str,
    pub activity_history: &'static str,
    pub activity_history_sub: &'static str,
    pub no_activity_history_title: &'static str,
    pub no_activity_history_text: &'static str,
}

pub fn copy(lang: PortalLang) -> Copy {
    match lang {
        PortalLang::En => Copy {
            portal: "Client Portal",
            dashboard: "Journey",
            updates: "Updates",
            proposals: "Proposals",
            contracts: "Contracts",
            payments: "Payments",
            documents: "Documents",
            applications: "Applications",
            visa: "Visa",
            profile: "Profile",
            messages: "Messages",
            reminders: "Reminders",
            sign_out: "Sign Out",
            loading: "Loading…",
            retry: "Try Again",
            what_to_do_next: "What to Do Next",
            all_caught_up: "You are all caught up. We will notify you here as soon as there is a new step.",
            journey_stages: "Your journey progress",
            recent_activity: "Recent Activity",
            mark_all_read: "Mark All Read",
            mark_read: "Mark Read",
            updates_sub: "Notifications, stage milestones, and consultant updates.",
            reminders_sub: "Upcoming appointments, payment due dates, and document expiries.",
            documents_sub: "Upload required documents with a tap, check review status, or re-upload if returned.",
            applications_sub: "Follow your school and program applications live from draft to enrollment.",
            visa_sub: "Track your visa preparation, lodgement, biometrics, and decision live.",
            payments_sub: "View your invoices, pay online via Stripe, and open official payment receipts.",
            proposals_sub: "Review proposals prepared for you, leave comments, request revisions, or confirm.",
            contracts_sub: "Read your agreements and complete electronic signing.",
            profile_sub: "Your folio details, assigned team, regional preferences, and full case history.",
            messages_sub: "Chat directly with your assigned WISE consultant.",
            upload_document: "Upload Document",
            reupload: "Re-upload",
            download: "Download",
            rejection_reason: "Reason returned",
            pay_online_stripe: "Pay Online with Stripe",
            view_receipt: "Receipt",
            confirm_proposal: "Confirm & Accept Proposal",
            request_revision: "Request Revision",
            post_comment: "Post Comment",
            sign_contract: "Sign Contract Electronically",
            send: "Send",
            save_preferences: "Save Preferences",
            preferences_saved: "Preferences saved.",
            appointments: "Appointments",
            group_case: "Case",
            group_billing: "Agreements & Billing",
            group_communication: "Communication",
            group_account: "Account",
            more: "More",
            close: "Close",
            language: "Language",
            active_applications: "Active School Applications",
            active_visa_files: "Active Visa Files",
            admission_officer: "Admission Officer",
            all_caught_up_title: "You're All Caught Up",
            assigned_team: "Assigned WISE Team",
            branch: "Branch",
            case_history: "Case History",
            case_officer: "Case Officer",
            co_applicants: "Co-Applicants & Dependents",
            consultant: "Consultant",
            created: "Created",
            currency: "Currency",
            dashboard_error_title: "We Couldn't Load Your Journey",
            date_format: "Date Format",
            date_of_birth: "Date of Birth",
            destination: "Destination",
            email: "Email",
            engagements: "Engagements",
            folio: "Folio",
            full_name: "Full Name",
            invoice: "Invoice",
            message_consultant: "Message Consultant",
            nationality: "Nationality",
            needs_reupload: "Needs Re-upload",
            no_activity_text: "Updates from your consultant and changes to your case will appear here.",
            no_activity_title: "No Recent Activity Yet",
            no_contracts: "No Contracts Yet",
            no_contracts_hint: "Agreements prepared for you will appear here for review and signing.",
            no_documents: "No Documents Yet",
            no_documents_hint: "Upload your required documents so your consultant can review them.",
            no_engagements: "No Consultant Engagements Yet",
            no_engagements_hint: "Calls, meetings, and notes from your consultant will be listed here.",
            no_payments: "No Payments Yet",
            no_payments_hint: "Your payments and receipts will appear here once recorded.",
            no_proposals: "No Proposals Yet",
            no_proposals_hint: "Proposals sent to you will appear here for review.",
            not_assigned: "Not Assigned Yet",
            of: "of",
            open_invoices: "Open Invoices",
            opened: "Opened",
            personal_information: "Personal Information",
            phone: "Phone",
            phone_number: "Phone Number",
            phone_region: "Phone Region",
            preferences: "Preferences",
            processing_officer: "Processing Officer",
            profile_error_hint: "Check your connection, then try again. If it keeps happening, message your consultant.",
            profile_error_title: "We Couldn't Load Your Profile",
            residence: "Residence",
            saving: "Saving…",
            signed: "Signed",
            step: "Step",
            step_completed: "Completed",
            step_current: "Current Step",
            step_upcoming: "Upcoming",
            timezone: "Timezone",
            under_review: "Under Review",
            unread_updates: "Unread Updates",
            upload_document_tc: "Upload Document",
            uploaded: "Uploaded",
            view_updates: "View Updates",
            lead_details: "Lead Details",
            source: "Source",
            interest_program: "Interest / Program",
            partner: "Partner",
            home_address: "Home Address",
            activity_history: "Activity & History",
            activity_history_sub: "Stage changes, assignments, schedules, engagements, and events.",
            no_activity_history_title: "No Activity Yet",
            no_activity_history_text: "Stage changes, assignments, schedules, and engagements will appear here.",
        },
        PortalLang::Fil => Copy {
            portal: "Portal ng kliyente",
            dashboard: "Paglalakbay",
            updates: "Mga Balita",
            proposals: "Mga Panukala",
            contracts: "Mga Kontrata",
            payments: "Mga Bayad",
            documents: "Mga Dokumento",
            applications: "Mga Aplikasyon",
            visa: "Visa",
            profile: "Profile",
            messages: "Mga Mensahe",
            reminders: "Mga Paalala",
            sign_out: "Mag-sign out",
            loading: "Naglo-load…",
            retry: "Subukan muli",
            what_to_do_next: "Susunod na gagawin",
            all_caught_up: "Kumpleto na ang lahat sa ngayon. Aabisuhan ka namin dito kapag may bagong hakbang.",
            journey_stages: "Progreso ng iyong kaso",
            recent_activity: "Kamakailang aktibidad",
            mark_all_read: "Markahan lahat na nabasa",
            mark_read: "Nabasa na",
            updates_sub: "Mga abiso, yugto ng kaso, at ulat mula sa iyong consultant.",
            reminders_sub: "Mga nakatakdang pulong, takdang petsa ng bayad, at bisa ng dokumento.",
            documents_sub: "Mag-upload ng dokumento sa isang tap, tingnan ang status, o mag-upload muli kung ibinalik.",
            applications_sub: "Subaybayan nang live ang iyong aplikasyon sa paaralan mula draft hanggang enrollment.",
            visa_sub: "Subaybayan nang live ang paghahanda, pagpasa, biometrics, at desisyon ng iyong visa.",
            payments_sub: "Tingnan ang iyong mga invoice, magbayad online gamit ang Stripe, at kunin ang resibo.",
            proposals_sub: "Suriin ang mga panukala, mag-iwan ng komento, humiling ng pagbabago, o kumpirmahin.",
            contracts_sub: "Basahin ang iyong mga kontrata at pumirma nang elektroniko.",
            profile_sub: "Mga detalye ng iyong folio, nakatalagang team, mga setting, at buong kasaysayan.",
            messages_sub: "Makipag-usap nang direkta sa iyong WISE consultant.",
            upload_document: "Mag-upload ng dokumento",
            reupload: "Mag-upload muli",
            download: "I-download",
            rejection_reason: "Dahilan ng pagbalik",
            pay_online_stripe: "Magbayad online gamit ang Stripe",
            view_receipt: "Resibo",
            confirm_proposal: "Kumpirmahin at tanggapin",
            request_revision: "Humiling ng pagbabago",
            post_comment: "Magpadala ng komento",
            sign_contract: "Pumirma nang elektroniko",
            send: "Ipadala",
            save_preferences: "I-save ang mga setting",
            preferences_saved: "Na-save na ang mga setting.",
            appointments: "Mga Pulong",
            group_case: "Kaso",
            group_billing: "Mga Kasunduan at Bayarin",
            group_communication: "Komunikasyon",
            group_account: "Account",
            more: "Iba Pa",
            close: "Isara",
            language: "Wika",
            active_applications: "Mga Aktibong Aplikasyon sa Paaralan",
            active_visa_files: "Mga Aktibong Visa File",
            admission_officer: "Admission Officer",
            all_caught_up_title: "Kumpleto na ang Lahat",
            assigned_team: "Nakatalagang WISE Team",
            branch: "Branch",
            case_history: "Kasaysayan ng Kaso",
            case_officer: "Case Officer",
            co_applicants: "Mga Kasamang Aplikante at Dependent",
            consultant: "Consultant",
            created: "Ginawa",
            currency: "Currency",
            dashboard_error_title: "Hindi Ma-load ang Iyong Paglalakbay",
            date_format: "Format ng Petsa",
            date_of_birth: "Petsa ng Kapanganakan",
            destination: "Destinasyon",
            email: "Email",
            engagements: "Mga Pakikipag-ugnayan",
            folio: "Folio",
            full_name: "Buong Pangalan",
            invoice: "Invoice",
            message_consultant: "Mag-message sa Consultant",
            nationality: "Nasyonalidad",
            needs_reupload: "Kailangang I-upload Muli",
            no_activity_text: "Lalabas dito ang mga update mula sa iyong consultant at mga pagbabago sa iyong kaso.",
            no_activity_title: "Wala Pang Kamakailang Aktibidad",
            no_contracts: "Wala Pang Kontrata",
            no_contracts_hint: "Lalabas dito ang mga kasunduang inihanda para sa iyo para suriin at pirmahan.",
            no_documents: "Wala Pang Dokumento",
            no_documents_hint: "I-upload ang mga kinakailangang dokumento para masuri ng iyong consultant.",
            no_engagements: "Wala Pang Pakikipag-ugnayan ng Consultant",
            no_engagements_hint: "Ililista dito ang mga tawag, pulong, at tala mula sa iyong consultant.",
            no_payments: "Wala Pang Bayad",
            no_payments_hint: "Lalabas dito ang iyong mga bayad at resibo kapag naitala na.",
            no_proposals: "Wala Pang Panukala",
            no_proposals_hint: "Lalabas dito ang mga panukalang ipinadala sa iyo para suriin.",
            not_assigned: "Hindi Pa Nakatalaga",
            of: "ng",
            open_invoices: "Mga Bukas na Invoice",
            opened: "Binuksan",
            personal_information: "Personal na Impormasyon",
            phone: "Telepono",
            phone_number: "Numero ng Telepono",
            phone_region: "Rehiyon ng Telepono",
            preferences: "Mga Setting",
            processing_officer: "Processing Officer",
            profile_error_hint: "Suriin ang iyong koneksyon at subukan muli. Kung magpapatuloy, mag-message sa iyong consultant.",
            profile_error_title: "Hindi Ma-load ang Iyong Profile",
            residence: "Tirahan",
            saving: "Sine-save…",
            signed: "Pinirmahan",
            step: "Hakbang",
            step_completed: "Tapos na",
            step_current: "Kasalukuyang Hakbang",
            step_upcoming: "Susunod",
            timezone: "Timezone",
            under_review: "Sinusuri",
            unread_updates: "Hindi Pa Nababasang Update",
            upload_document_tc: "Mag-upload ng Dokumento",
            uploaded: "Na-upload",
            view_updates: "Tingnan ang mga Update",
            lead_details: "Detalye ng Lead",
            source: "Pinagmulan",
            interest_program: "Interes / Programa",
            partner: "Partner",
            home_address: "Tirahan (Address)",
            activity_history: "Aktibidad at Kasaysayan",
            activity_history_sub: "Mga pagbabago sa stage, assignment, schedule, engagement, at event.",
            no_activity_history_title: "Wala Pang Aktibidad",
            no_activity_history_text: "Lalabas dito ang mga pagbabago sa stage, assignment, schedule, at engagement.",
        },
    }
}

const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTHS_FIL: [&str; 12] = [
    "Ene", "Peb", "Mar", "Abr", "May", "Hun", "Hul", "Ago", "Set", "Okt", "Nob", "Dis",
];

/// Format `YYYY-MM-DD` or `YYYY-MM-DD HH:MM` using the portal locale and chosen date format.
pub fn format_portal_date_with(value: &str, lang: PortalLang, fmt: PortalDateFormat) -> String {
    let mut parts = value.split_whitespace();
    let date = parts.next().unwrap_or(value);
    let time = parts.next();
    let Some((year, rest)) = date.split_once('-') else {
        return value.to_owned();
    };
    let Some((month, day)) = rest.split_once('-') else {
        return value.to_owned();
    };
    let Ok(month_index) = month.parse::<usize>() else {
        return value.to_owned();
    };
    if !(1..=12).contains(&month_index) {
        return value.to_owned();
    }
    let day_trim = day.trim_start_matches('0');
    let day_num = if day_trim.is_empty() { "0" } else { day_trim };
    let formatted = match fmt {
        PortalDateFormat::Iso => format!("{year}-{month}-{day}"),
        PortalDateFormat::Dmy => format!("{day}/{month}/{year}"),
        PortalDateFormat::Mdy => format!("{month}/{day}/{year}"),
        PortalDateFormat::Locale => {
            let month_name = match lang {
                PortalLang::En => MONTHS_EN[month_index - 1],
                PortalLang::Fil => MONTHS_FIL[month_index - 1],
            };
            match lang {
                PortalLang::En => format!("{month_name} {day_num}, {year}"),
                PortalLang::Fil => format!("{day_num} {month_name} {year}"),
            }
        }
    };
    match time {
        Some(t) => format!("{formatted} {t}"),
        None => formatted,
    }
}

#[allow(dead_code)]
pub fn format_portal_date(value: &str, lang: PortalLang) -> String {
    format_portal_date_with(value, lang, PortalDateFormat::Locale)
}

/// Format a phone number cleanly for the selected region (PH, AU, CA, US, GB, etc.).
pub fn format_portal_phone(raw: &str, region: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "—".to_owned();
    }
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    match region.trim().to_ascii_uppercase().as_str() {
        "PH" => {
            if digits.len() == 11 && digits.starts_with("09") {
                format!("+63 {} {} {}", &digits[1..4], &digits[4..7], &digits[7..11])
            } else if digits.len() == 12 && digits.starts_with("639") {
                format!("+63 {} {} {}", &digits[2..5], &digits[5..8], &digits[8..12])
            } else {
                trimmed.to_owned()
            }
        }
        "AU" => {
            if digits.len() == 10 && digits.starts_with("04") {
                format!("+61 {} {} {}", &digits[1..4], &digits[4..7], &digits[7..10])
            } else if digits.len() == 11 && digits.starts_with("614") {
                format!("+61 {} {} {}", &digits[2..5], &digits[5..8], &digits[8..11])
            } else {
                trimmed.to_owned()
            }
        }
        "US" | "CA" => {
            if digits.len() == 10 {
                format!("+1 ({}) {}-{}", &digits[0..3], &digits[3..6], &digits[6..10])
            } else if digits.len() == 11 && digits.starts_with('1') {
                format!("+1 ({}) {}-{}", &digits[1..4], &digits[4..7], &digits[7..11])
            } else {
                trimmed.to_owned()
            }
        }
        "GB" => {
            if digits.len() == 11 && digits.starts_with("07") {
                format!("+44 {} {}", &digits[1..5], &digits[5..11])
            } else {
                trimmed.to_owned()
            }
        }
        _ => trimmed.to_owned(),
    }
}

/// Format minor units (centavos / cents) in the given 3-letter ISO currency code.
pub fn format_portal_money(amount_minor: i64, currency: &str) -> String {
    let sign = if amount_minor < 0 { "-" } else { "" };
    let abs = amount_minor.unsigned_abs();
    let major = abs / 100;
    let minor = abs % 100;
    let major_str = major.to_string();
    let mut grouped = String::with_capacity(major_str.len() + major_str.len() / 3);
    for (idx, ch) in major_str.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    let code = currency.trim().to_ascii_uppercase();
    let symbol = match code.as_str() {
        "PHP" => "₱",
        "USD" => "$",
        "AUD" => "A$",
        "CAD" => "C$",
        "NZD" => "NZ$",
        "GBP" => "£",
        "EUR" => "€",
        "SGD" => "S$",
        _ => "",
    };
    if symbol.is_empty() {
        format!("{sign}{code} {grouped}.{minor:02}")
    } else {
        format!("{sign}{symbol}{grouped}.{minor:02} {code}")
    }
}

pub fn format_status_label(raw: &str) -> String {
    raw.split('_')
        .filter(|p| !p.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut out = first.to_uppercase().to_string();
                    out.push_str(chars.as_str());
                    out
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Copy)]
pub struct PortalLocale {
    lang: Signal<PortalLang>,
    date_format: Signal<PortalDateFormat>,
    phone_region: Signal<String>,
    currency: Signal<Option<String>>,
}

impl PortalLocale {
    pub fn lang(self) -> PortalLang {
        (self.lang)()
    }

    pub fn date_format(self) -> PortalDateFormat {
        (self.date_format)()
    }

    pub fn phone_region(self) -> String {
        (self.phone_region)()
    }

    #[allow(dead_code)]
    pub fn currency(self) -> Option<String> {
        (self.currency)()
    }

    pub fn set(mut self, lang: PortalLang) {
        self.lang.set(lang);
    }

    pub fn set_date_format(mut self, fmt: PortalDateFormat) {
        self.date_format.set(fmt);
    }

    pub fn set_phone_region(mut self, region: String) {
        self.phone_region.set(region);
    }

    pub fn set_currency(mut self, currency: Option<String>) {
        self.currency.set(currency);
    }

    pub fn text(self) -> Copy {
        copy(self.lang())
    }

    pub fn fmt_date(self, value: &str) -> String {
        format_portal_date_with(value, self.lang(), self.date_format())
    }

    pub fn fmt_phone(self, value: &str) -> String {
        format_portal_phone(value, &self.phone_region())
    }
}

pub fn use_portal_locale_provider() -> PortalLocale {
    let auth = use_auth();
    let initial_lang = auth
        .client()
        .and_then(|c| c.portal_user.preferred_language)
        .as_deref()
        .map(|code| PortalLang::from_code(Some(code)))
        .unwrap_or(PortalLang::En);
    use_context_provider(|| PortalLocale {
        lang: Signal::new(initial_lang),
        date_format: Signal::new(PortalDateFormat::Locale),
        phone_region: Signal::new("PH".to_owned()),
        currency: Signal::new(None),
    })
}

pub fn use_portal_locale() -> PortalLocale {
    use_context::<PortalLocale>()
}
