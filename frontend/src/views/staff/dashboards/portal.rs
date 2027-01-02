#![allow(dead_code)]
use dioxus::prelude::*;

use crate::access::use_access;
use crate::routes::Route;
use crate::state::{format_money, Dashboard, Workspace, TODAY};

/// One feature row on a department dashboard.
#[derive(Clone, PartialEq)]
pub struct WorkLink {
    pub label: String,
    pub detail: String,
    pub count: String,
    pub route: Route,
}

/// One line in the department rankings table.
#[derive(Clone, PartialEq)]
pub struct RankRow {
    pub label: String,
    pub value: String,
}

/// Feature links and rankings for one department home.
#[derive(Clone, PartialEq)]
pub struct DepartmentWork {
    pub links: Vec<WorkLink>,
    pub rankings_title: String,
    pub rankings: Vec<RankRow>,
}

impl DepartmentWork {
    pub fn marketing(ws: &Workspace) -> Self {
        let registrations: usize = ws
            .events
            .iter()
            .map(|event| event.registrations.len())
            .sum();
        let website = ws
            .leads
            .iter()
            .filter(|lead| lead.source == "Website")
            .count();
        let walk_in = ws
            .leads
            .iter()
            .filter(|lead| lead.source == "Walk-in")
            .count();
        Self {
            rankings_title: "Leads by source".into(),
            rankings: tally(ws.leads.iter().map(|lead| lead.source.clone())),
            links: vec![
                link(
                    "Leads",
                    "Add, update, assign, notes, reassignment history, duplicates, and import or export.",
                    ws.leads.len(),
                    Route::MarketingLeads {},
                ),
                link(
                    "Events",
                    &format!("{registrations} lead registrations"),
                    ws.events.len(),
                    Route::MarketingEvents {},
                ),
                link(
                    "FSW leads",
                    "FSW leads management.",
                    ws.leads.iter().filter(|lead| lead.fsw).count(),
                    Route::MarketingFsw {},
                ),
                link(
                    "Web forms",
                    "Capture a lead into the lead list.",
                    website,
                    Route::MarketingForms {},
                ),
                link(
                    "Walk-in",
                    "Register a walk-in into the lead list.",
                    walk_in,
                    Route::MarketingWalkIn {},
                ),
            ],
        }
    }

    pub fn sales(ws: &Workspace, manager: bool) -> Self {
        let mut links = vec![
            link(
                "Leads",
                "Listings, assignments, engagements, and the top 50.",
                ws.leads.len(),
                Route::SalesLeads {},
            ),
            link(
                "Pipeline",
                "Visual pipeline with custom stages.",
                ws.leads.len() + ws.clients.len(),
                Route::SalesPipeline {},
            ),
            link(
                "Clients",
                "Profiles, engagements, payments, stages, documents, and endorsement.",
                ws.clients.len(),
                Route::SalesClients {},
            ),
            link(
                "Proposals",
                "Study programs and other services, with confirmation.",
                ws.proposals.len(),
                Route::SalesProposals {},
            ),
            link(
                "Appointments",
                "Booking with conflict detection.",
                ws.calendar.len(),
                Route::SalesAppointments {},
            ),
            link(
                "Follow-ups",
                "After a proposal is sent or viewed.",
                ws.tasks
                    .iter()
                    .filter(|task| task.kind == "follow_up")
                    .count(),
                Route::SalesFollowUps {},
            ),
            link(
                "Lookups",
                "Appointments, schools and programs, contracts, and payments.",
                ws.calendar.len() + ws.schools.len() + ws.contracts.len() + ws.payments.len(),
                Route::SalesLookups {},
            ),
        ];
        if manager {
            let waiting = ws
                .proposals
                .iter()
                .filter(|proposal| {
                    proposal.status == "pending"
                        || proposal.status == "draft"
                        || proposal.approvals_done < proposal.approvals_needed
                })
                .count();
            links.push(link(
                "Approvals",
                "Multi-level approval when the price or discount needs it.",
                waiting,
                Route::SalesApprovals {},
            ));
            links.push(link(
                "Rankings",
                "Team rankings and performance.",
                ws.people("case_officer").len(),
                Route::SalesRankings {},
            ));
        }
        let mut ranks: Vec<(String, usize)> = ws
            .people("case_officer")
            .into_iter()
            .map(|(id, name)| {
                let conversions = ws
                    .leads
                    .iter()
                    .filter(|lead| lead.assigned_to == id && lead.stage == "Converted")
                    .count();
                (name, conversions)
            })
            .collect();
        ranks.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        ranks.truncate(5);
        Self {
            rankings_title: "Team rankings".into(),
            rankings: ranks
                .into_iter()
                .map(|(label, conversions)| RankRow {
                    label,
                    value: format!("{conversions} converted"),
                })
                .collect(),
            links,
        }
    }

    pub fn finance(ws: &Workspace) -> Self {
        let collected = ws
            .payments
            .iter()
            .filter(|payment| payment.kind != "refund")
            .count();
        Self {
            rankings_title: "Collected by currency".into(),
            rankings: currency_rankings(ws),
            links: vec![
                link(
                    "Client lookup",
                    "Find a client before recording a payment or contract.",
                    ws.clients.len(),
                    Route::FinanceClients {},
                ),
                link(
                    "Payments",
                    "Payments for confirmed proposals.",
                    ws.payments.len(),
                    Route::FinancePayments {},
                ),
                link(
                    "Contracts",
                    "Initial consultation, education services, generic services, and retainer.",
                    ws.contracts.len(),
                    Route::FinanceContracts {},
                ),
                link(
                    "Invoices",
                    "Partial payments, refunds, reminders, and direct payment.",
                    ws.invoices.len(),
                    Route::FinanceInvoices {},
                ),
                link(
                    "Renewals",
                    "Contract renewals and expiry alerts.",
                    ws.contracts
                        .iter()
                        .filter(|contract| contract.renewal_alert)
                        .count(),
                    Route::FinanceRenewals {},
                ),
                link(
                    "Revenue",
                    "Collected payments, kept in the currency they were recorded in.",
                    collected,
                    Route::FinanceReports {},
                ),
            ],
        }
    }

    pub fn documentation(ws: &Workspace) -> Self {
        let reminders = ws
            .documents
            .iter()
            .filter(|document| {
                matches!(document.kind.as_str(), "passport" | "permit" | "test")
                    && document.expires.as_str() <= "2027-03-01"
            })
            .count();
        Self {
            rankings_title: "Documents by type".into(),
            rankings: tally(ws.documents.iter().map(|document| document.kind.clone())),
            links: vec![
                link(
                    "Clients",
                    "Assign officers, and look up clients, proposals, and contracts.",
                    ws.clients.len(),
                    Route::DocumentationClients {},
                ),
                link(
                    "Documents",
                    "Upload, watermarked download, and access log.",
                    ws.documents.len(),
                    Route::DocumentationDocuments {},
                ),
                link(
                    "Stages",
                    "Client progress from intake through completion.",
                    ws.clients.len(),
                    Route::DocumentationStages {},
                ),
                link(
                    "Reminders",
                    &format!(
                        "Passport, permit, and test results due by 2027-03-01. Today is {TODAY}."
                    ),
                    reminders,
                    Route::DocumentationReminders {},
                ),
            ],
        }
    }

    /// Department links and rankings from a dashboard GraphQL payload.
    pub fn from_dashboard(
        rankings_title: impl Into<String>,
        dash: &Dashboard,
        routes: &[(&str, Route)],
        manager_only: &[&str],
        manager: bool,
    ) -> Self {
        let links = dash
            .links
            .iter()
            .filter(|link| manager || !manager_only.contains(&link.label.as_str()))
            .filter_map(|link| {
                let route = routes
                    .iter()
                    .find(|(label, _)| *label == link.label)
                    .map(|(_, route)| route.clone())?;
                Some(WorkLink {
                    label: link.label.clone(),
                    detail: link.detail.clone(),
                    count: link.count.to_string(),
                    route,
                })
            })
            .collect();
        Self {
            rankings_title: rankings_title.into(),
            rankings: dash
                .ranks
                .iter()
                .take(5)
                .map(|rank| RankRow {
                    label: rank.label.clone(),
                    value: rank.value.clone(),
                })
                .collect(),
            links,
        }
    }
}

fn link(label: &str, detail: &str, count: usize, route: Route) -> WorkLink {
    WorkLink {
        label: label.to_owned(),
        detail: detail.to_owned(),
        count: count.to_string(),
        route,
    }
}

fn tally(keys: impl IntoIterator<Item = String>) -> Vec<RankRow> {
    let mut rows: Vec<(String, usize)> = Vec::new();
    for key in keys {
        let key = {
            let trimmed = key.trim();
            if trimmed.is_empty() {
                "Unassigned".to_owned()
            } else {
                trimmed.to_owned()
            }
        };
        if let Some(row) = rows.iter_mut().find(|row| row.0 == key) {
            row.1 += 1;
        } else {
            rows.push((key, 1));
        }
    }
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows.truncate(5);
    rows.into_iter()
        .map(|(label, count)| RankRow {
            label,
            value: count.to_string(),
        })
        .collect()
}

fn currency_rankings(ws: &Workspace) -> Vec<RankRow> {
    let mut rows: Vec<(String, i64)> = Vec::new();
    for payment in ws
        .payments
        .iter()
        .filter(|payment| payment.kind != "refund")
    {
        if let Some(row) = rows.iter_mut().find(|row| row.0 == payment.currency) {
            row.1 += payment.amount;
        } else {
            rows.push((payment.currency.clone(), payment.amount));
        }
    }
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows.truncate(5);
    rows.into_iter()
        .map(|(currency, amount)| RankRow {
            label: currency.clone(),
            value: format_money(amount, &currency),
        })
        .collect()
}

/// Feature list, rankings, and the tools every staff department shares.
#[component]
pub fn DepartmentPortal(work: DepartmentWork) -> Element {
    let admin = use_access().admin;
    let nav = navigator();
    if admin {
        return rsx! {};
    }
    let DepartmentWork {
        links,
        rankings_title,
        rankings,
    } = work;
    let shared = vec![
        ("Notifications".to_owned(), Route::Notifications {}),
        ("Tasks".to_owned(), Route::Tasks {}),
        ("Calendar".to_owned(), Route::Calendar {}),
        ("Chats".to_owned(), Route::Chats { conversation: None }),
        ("Security".to_owned(), Route::Security {}),
    ];

    rsx! {
        section { class: "portal-stack department-portal",
            section { class: "card",
                div { class: "data-table-wrap",
                    table { class: "data-table",
                        thead {
                            tr {
                                th { "Feature" }
                                th { "What it covers" }
                                th { class: "data-table-num", "Count" }
                                th { "" }
                            }
                        }
                        tbody {
                            for link in links.iter() {
                                tr { key: "{link.label}",
                                    td { "{link.label}" }
                                    td { "{link.detail}" }
                                    td { class: "data-table-num", "{link.count}" }
                                    td {
                                        button {
                                            class: "card-link",
                                            r#type: "button",
                                            onclick: {
                                                let route = link.route.clone();
                                                move |_| {
                                                    nav.push(route.clone());
                                                }
                                            },
                                            "Open"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "chart-grid",
                section { class: "card",
                    header { class: "card-head",
                        div { class: "card-head-text",
                            h3 { class: "card-title", "{rankings_title}" }
                            p { class: "card-desc", "Top of this department" }
                        }
                    }
                    div { class: "data-table-wrap",
                        table { class: "data-table",
                            thead {
                                tr {
                                    th { "Rank" }
                                    th { "Name" }
                                    th { class: "data-table-num", "Value" }
                                }
                            }
                            tbody {
                                if rankings.is_empty() {
                                    tr {
                                        td { colspan: "3", "Nothing to rank yet." }
                                    }
                                }
                                for (index , row) in rankings.iter().enumerate() {
                                    tr { key: "{index}-{row.label}",
                                        td { "{index + 1}" }
                                        td { "{row.label}" }
                                        td { class: "data-table-num", "{row.value}" }
                                    }
                                }
                            }
                        }
                    }
                }
                section { class: "card",
                    header { class: "card-head",
                        div { class: "card-head-text",
                            h3 { class: "card-title", "Shared" }
                            p { class: "card-desc",
                                "Notifications, tasks, calendar, chats, and security."
                            }
                        }
                    }
                    div { class: "portal-inline",
                        for (label , route) in shared {
                            button {
                                key: "{label}",
                                class: "card-link",
                                r#type: "button",
                                onclick: {
                                    let route = route.clone();
                                    move |_| {
                                        nav.push(route.clone());
                                    }
                                },
                                "{label}"
                            }
                        }
                    }
                }
            }
        }
    }
}
