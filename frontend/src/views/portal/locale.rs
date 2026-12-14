use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PortalLang {
    En,
    Fil,
}

#[derive(Clone, Copy)]
pub struct Copy {
    pub portal: &'static str,
    pub dashboard: &'static str,
    pub updates: &'static str,
    pub proposals: &'static str,
    pub contracts: &'static str,
    pub payments: &'static str,
    pub documents: &'static str,
    pub profile: &'static str,
    pub messages: &'static str,
    pub reminders: &'static str,
    pub sign_out: &'static str,
    pub dash_sub: &'static str,
    pub updates_sub: &'static str,
    pub proposals_sub: &'static str,
    pub contracts_sub: &'static str,
    pub payments_sub: &'static str,
    pub documents_sub: &'static str,
    pub profile_sub: &'static str,
    pub messages_sub: &'static str,
    pub reminders_sub: &'static str,
    pub open_proposals: &'static str,
    pub balance_due: &'static str,
    pub expiring_documents: &'static str,
    pub next_appointment: &'static str,
    pub none_scheduled: &'static str,
    pub stage: &'static str,
    pub officer: &'static str,
    pub confirm: &'static str,
    pub accept: &'static str,
    pub reject: &'static str,
    pub signature: &'static str,
    pub request_revision: &'static str,
    pub note: &'static str,
    pub pay: &'static str,
    pub upload: &'static str,
    pub send: &'static str,
    pub message: &'static str,
    pub document_name: &'static str,
    pub document_type: &'static str,
    pub engagements: &'static str,
    pub back_proposals: &'static str,
    pub back_contracts: &'static str,
    pub items: &'static str,
    pub versions: &'static str,
    pub comments: &'static str,
    pub you: &'static str,
    pub appointments: &'static str,
    pub invoices: &'static str,
    pub signed: &'static str,
    pub all: &'static str,
    pub unread: &'static str,
    pub not_found: &'static str,
    pub missing_client: &'static str,
}

pub fn copy(lang: PortalLang) -> Copy {
    match lang {
        PortalLang::En => Copy {
            portal: "Client portal",
            dashboard: "Dashboard",
            updates: "Updates",
            proposals: "Proposals",
            contracts: "Contracts",
            payments: "Payments",
            documents: "Documents",
            profile: "Profile",
            messages: "Messages",
            reminders: "Reminders",
            sign_out: "Sign out",
            dash_sub: "Your application, balance, and next step.",
            updates_sub: "Open a row to mark it read.",
            proposals_sub: "Look up, confirm, or ask for a revision.",
            contracts_sub: "Look up and confirm your contracts.",
            payments_sub: "Payment history and Stripe, in your currency.",
            documents_sub: "Your documents and expiry dates.",
            profile_sub: "Your details and engagement history.",
            messages_sub: "Message your case officer.",
            reminders_sub: "Document expiry and upcoming appointments.",
            open_proposals: "Open proposals",
            balance_due: "Balance due",
            expiring_documents: "Expiring documents",
            next_appointment: "Next appointment",
            none_scheduled: "None scheduled",
            stage: "Stage",
            officer: "Officer",
            confirm: "Confirm",
            accept: "Accept",
            reject: "Reject",
            signature: "Name to sign",
            request_revision: "Request revision",
            note: "Note",
            pay: "Pay",
            upload: "Upload",
            send: "Send",
            message: "Message",
            document_name: "Document name",
            document_type: "Type",
            engagements: "Engagements",
            back_proposals: "Back to proposals",
            back_contracts: "Back to contracts",
            items: "Items",
            versions: "Versions",
            comments: "Comments",
            you: "You",
            appointments: "Appointments",
            invoices: "Invoices",
            signed: "Signed",
            all: "All",
            unread: "Unread",
            not_found: "This record is not on your folio.",
            missing_client: "Client folio not found.",
        },
        PortalLang::Fil => Copy {
            portal: "Portal ng kliyente",
            dashboard: "Buod",
            updates: "Mga update",
            proposals: "Mga proposal",
            contracts: "Mga kontrata",
            payments: "Mga bayad",
            documents: "Mga dokumento",
            profile: "Profile",
            messages: "Mga mensahe",
            reminders: "Mga paalala",
            sign_out: "Mag-sign out",
            dash_sub: "Ang iyong aplikasyon, balanse, at susunod na hakbang.",
            updates_sub: "Buksan ang isang row para markahan itong nabasa.",
            proposals_sub: "Tingnan, kumpirmahin, o humingi ng rebisyon.",
            contracts_sub: "Tingnan at kumpirmahin ang iyong mga kontrata.",
            payments_sub: "Kasaysayan ng bayad at Stripe, sa iyong pera.",
            documents_sub: "Ang iyong mga dokumento at petsa ng pag-expire.",
            profile_sub: "Ang iyong detalye at kasaysayan ng pakikipag-ugnayan.",
            messages_sub: "Magmensahe sa iyong case officer.",
            reminders_sub: "Pag-expire ng dokumento at mga appointment.",
            open_proposals: "Bukas na proposal",
            balance_due: "Balanseng dapat bayaran",
            expiring_documents: "Malapit nang mag-expire",
            next_appointment: "Susunod na appointment",
            none_scheduled: "Walang naka-iskedyul",
            stage: "Yugto",
            officer: "Opisyal",
            confirm: "Kumpirmahin",
            accept: "Tanggapin",
            reject: "Tanggihan",
            signature: "Pangalan para sa lagda",
            request_revision: "Humingi ng rebisyon",
            note: "Tala",
            pay: "Magbayad",
            upload: "I-upload",
            send: "Ipadala",
            message: "Mensahe",
            document_name: "Pangalan ng dokumento",
            document_type: "Uri",
            engagements: "Mga pakikipag-ugnayan",
            back_proposals: "Bumalik sa mga proposal",
            back_contracts: "Bumalik sa mga kontrata",
            items: "Mga item",
            versions: "Mga bersyon",
            comments: "Mga komento",
            you: "Ikaw",
            appointments: "Mga appointment",
            invoices: "Mga invoice",
            signed: "Lagda",
            all: "Lahat",
            unread: "Hindi pa nababasa",
            not_found: "Wala ito sa iyong folio.",
            missing_client: "Hindi mahanap ang folio.",
        },
    }
}

const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTHS_FIL: [&str; 12] = [
    "Ene", "Peb", "Mar", "Abr", "May", "Hun", "Hul", "Ago", "Set", "Okt", "Nob", "Dis",
];

/// `2026-12-14` or `2026-12-14 15:00` in the portal locale. Other text is returned as-is.
pub fn format_portal_date(value: &str, lang: PortalLang) -> String {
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
    let day = day.trim_start_matches('0');
    let day = if day.is_empty() { "0" } else { day };
    let month_name = match lang {
        PortalLang::En => MONTHS_EN[month_index - 1],
        PortalLang::Fil => MONTHS_FIL[month_index - 1],
    };
    let formatted = match lang {
        PortalLang::En => format!("{month_name} {day}, {year}"),
        PortalLang::Fil => format!("{day} {month_name} {year}"),
    };
    match time {
        Some(time) => format!("{formatted} {time}"),
        None => formatted,
    }
}

#[derive(Clone, Copy)]
pub struct PortalLocale {
    lang: Signal<PortalLang>,
}

impl PortalLocale {
    pub fn lang(self) -> PortalLang {
        (self.lang)()
    }

    pub fn set(mut self, lang: PortalLang) {
        self.lang.set(lang);
    }

    pub fn text(self) -> Copy {
        copy(self.lang())
    }
}

pub fn use_portal_locale_provider() -> PortalLocale {
    use_context_provider(|| PortalLocale {
        lang: Signal::new(PortalLang::En),
    })
}

pub fn use_portal_locale() -> PortalLocale {
    use_context::<PortalLocale>()
}
