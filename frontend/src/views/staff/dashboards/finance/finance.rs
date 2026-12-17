use dioxus::prelude::*;

use crate::components::bar_chart::BarChart;
use crate::components::icons;
use crate::components::line_chart::{
    format_compact_currency, format_currency, ChartSeries, LineChart,
};
use crate::components::recent_transactions::{RecentTransactions, Transaction, TxStatus};
use crate::components::stat_card::{StatAccent, StatCard};
use crate::routes::Route;
use crate::state::{group_items, series_points, use_dashboard};
use crate::views::staff::dashboards::portal::{DepartmentPortal, DepartmentWork};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
#[allow(dead_code)]
fn month_index(date: &str) -> Option<usize> {
    date.get(5..7)?
        .parse::<usize>()
        .ok()
        .and_then(|m| m.checked_sub(1))
        .filter(|m| *m < 12)
}

#[component]
pub fn FinanceDashboard() -> Element {
    let nav = navigator();
    let dash = use_dashboard("finance");
    let model = dash.read();
    let mut active = use_signal(|| "collected");
    let monthly = series_points(&model, "collected");
    let currencies = group_items(&model, "currencies");
    let by_currency: Vec<f64> = currencies.iter().map(|item| item.value).collect();
    let card_value = |id: &str| {
        model
            .cards
            .iter()
            .find(|card| card.id == id)
            .map(|card| (card.value.clone(), card.change.clone(), card.points.clone()))
            .unwrap_or_else(|| ("0".into(), "0% from last month".into(), vec![0.0; 12]))
    };
    let (collected_value, collected_change, collected_points) = card_value("collected");
    let (outstanding_value, outstanding_change, outstanding_points) = card_value("outstanding");
    let (refunds_value, refunds_change, refunds_points) = card_value("refunds");
    let (expiring_value, expiring_change, expiring_points) = card_value("expiring");
    let collected = monthly.last().copied().unwrap_or(0.0);
    let cards = [
        (
            "collected",
            "Collected",
            collected_value,
            collected_change,
            icons::TRENDING_UP,
            StatAccent::Blue,
            if collected_points.is_empty() {
                monthly.clone()
            } else {
                collected_points
            },
        ),
        (
            "outstanding",
            "Outstanding",
            outstanding_value,
            outstanding_change,
            icons::GAUGE,
            StatAccent::Orange,
            outstanding_points,
        ),
        (
            "refunds",
            "Refunds",
            refunds_value,
            refunds_change,
            icons::REFRESH_CW,
            StatAccent::Teal,
            refunds_points,
        ),
        (
            "expiring",
            "Renewals",
            expiring_value,
            expiring_change,
            icons::FILE_TEXT,
            StatAccent::Purple,
            expiring_points,
        ),
    ];
    let series = vec![ChartSeries::new(
        "Collected",
        "var(--chart-blue)",
        monthly.clone(),
    )];
    let currency_labels: Vec<String> = currencies.iter().map(|item| item.name.clone()).collect();
    let currency_series = vec![ChartSeries::new(
        "Collected",
        "var(--chart-teal)",
        by_currency,
    )];
    let labels: Vec<String> = MONTHS.iter().map(|m| m.to_string()).collect();
    let rankings: Vec<TableRowLite> = model
        .ranks
        .iter()
        .enumerate()
        .map(|(index, rank)| TableRowLite {
            rank: index + 1,
            label: rank.label.clone(),
            value: rank.value.clone(),
        })
        .collect();
    let recent: Vec<Transaction> = model
        .activity
        .iter()
        .take(8)
        .map(|row| Transaction {
            client: row.client.clone(),
            service: row.service.clone(),
            department: row.method.clone(),
            department_color: "var(--chart-blue)".into(),
            amount: row.amount,
            date: row.date.clone(),
            status: if row.status == "refunded" {
                TxStatus::Refunded
            } else if row.status == "pending" {
                TxStatus::Pending
            } else {
                TxStatus::Paid
            },
        })
        .collect();
    let work = DepartmentWork::from_dashboard(
        "Collected by currency",
        &model,
        &[
            ("Client lookup", Route::FinanceClients {}),
            ("Payments", Route::FinancePayments {}),
            ("Contracts", Route::FinanceContracts {}),
            ("Invoices", Route::FinanceInvoices {}),
            ("Renewals", Route::FinanceRenewals {}),
            ("Revenue", Route::FinanceReports {}),
        ],
        &[],
        true,
    );

    rsx! {
        section { class: "page page--finance",
            div { class: "page-header",
                h1 { class: "page-title", "Finance" }
                p { class: "page-sub", "Collections, outstanding invoices, refunds, and renewals." }
            }
            div { class: "stat-grid",
                for (id , title , value , change , icon , accent , data) in cards {
                    StatCard {
                        key: "{id}",
                        id,
                        title: title.to_owned(),
                        value,
                        change: change.to_owned(),
                        icon,
                        accent,
                        active: active() == id,
                        data,
                        on_activate: move |next| active.set(next),
                        on_drag_start: move |_| {},
                        on_drag_over: move |_| {},
                        on_drop: move |_| {},
                        on_drag_end: move |_| {},
                        on_move: move |_| {},
                    }
                }
            }
            div { class: "chart-grid",
                if active() == "outstanding" || active() == "refunds" || active() == "expiring" {
                    BarChart {
                        title: "By currency".to_owned(),
                        description: "Collected payments, kept in the currency they were recorded in.".to_owned(),
                        labels: currency_labels.clone(),
                        series: currency_series.clone(),
                        format_value: Callback::new(|v: f64| format_compact_currency(v)),
                        format_tooltip: Callback::new(|v: f64| format_currency(v)),
                        footer: Some("No conversion between currencies".to_owned()),
                        footer_icon: Some(icons::CHART_COLUMN),
                    }
                } else {
                    LineChart {
                        title: "Collected by month".to_owned(),
                        description: "Payments recorded in 2026, all currencies summed as major units.".to_owned(),
                        labels: labels.clone(),
                        series: series.clone(),
                        format_value: Callback::new(|v: f64| format_compact_currency(v)),
                        format_tooltip: Callback::new(|v: f64| format_currency(v)),
                        footer: Some(format!("Collected {}", format_currency(collected))),
                        footer_note: Some("January – December 2026".to_owned()),
                        footer_icon: Some(icons::TRENDING_UP),
                    }
                }
                section { class: "card",
                    header { class: "card-head",
                        div { class: "card-head-text",
                            h3 { class: "card-title", "Rankings" }
                            p { class: "card-desc", "Collected by currency" }
                        }
                    }
                    table { class: "data-table",
                        thead {
                            tr {
                                th { "Rank" }
                                th { "Currency" }
                                th { "Collected" }
                            }
                        }
                        tbody {
                            for row in rankings.iter() {
                                tr { key: "{row.label}",
                                    td { "{row.rank}" }
                                    td { "{row.label}" }
                                    td { "{row.value}" }
                                }
                            }
                        }
                    }
                }
            }
            RecentTransactions {
                transactions: recent,
                title: "Recent payments".to_owned(),
                description: "Latest amounts recorded in Finance.".to_owned(),
                on_view_all: move |_| {
                    nav.push(Route::FinancePayments {});
                },
            }
            DepartmentPortal { work }
        }
    }
}

struct TableRowLite {
    rank: usize,
    label: String,
    value: String,
}
