use dioxus::prelude::*;

use crate::components::bar_chart::BarChart;
use crate::components::icons;
use crate::components::line_chart::{
    format_compact_currency, format_currency, ChartSeries, LineChart,
};
use crate::components::recent_transactions::{RecentTransactions, Transaction, TxStatus};
use crate::components::stat_card::{StatAccent, StatCard};
use crate::routes::Route;
use crate::state::{format_money, use_workspace, CURRENCIES};
use crate::views::staff::dashboards::portal::{DepartmentPortal, DepartmentWork};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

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
    let ws = use_workspace().snapshot();
    let mut active = use_signal(|| "collected");
    let mut monthly = vec![0.0; 12];
    let mut by_currency = vec![0.0; CURRENCIES.len()];
    let mut refunds = 0.0;
    let mut collected = 0.0;
    for payment in &ws.payments {
        let major = payment.amount as f64 / 100.0;
        if payment.kind == "refund" {
            refunds += major;
            continue;
        }
        collected += major;
        if let Some(index) = month_index(&payment.at) {
            monthly[index] += major;
        }
        if let Some(index) = CURRENCIES.iter().position(|c| *c == payment.currency) {
            by_currency[index] += major;
        }
    }
    let outstanding: f64 = ws
        .invoices
        .iter()
        .map(|i| (i.total - i.paid).max(0) as f64 / 100.0)
        .sum();
    let expiring = ws.contracts.iter().filter(|c| c.renewal_alert).count();
    let cards = [
        (
            "collected",
            "Collected",
            format_currency(collected),
            "+ from recorded payments",
            icons::TRENDING_UP,
            StatAccent::Blue,
            monthly.clone(),
        ),
        (
            "outstanding",
            "Outstanding",
            format_currency(outstanding),
            "open on invoices",
            icons::GAUGE,
            StatAccent::Orange,
            vec![outstanding; 12],
        ),
        (
            "refunds",
            "Refunds",
            format_currency(refunds),
            "refunded this year",
            icons::REFRESH_CW,
            StatAccent::Teal,
            vec![refunds; 12],
        ),
        (
            "expiring",
            "Renewals",
            expiring.to_string(),
            "contracts flagged",
            icons::FILE_TEXT,
            StatAccent::Purple,
            vec![expiring as f64; 12],
        ),
    ];
    let series = vec![ChartSeries::new(
        "Collected",
        "var(--chart-blue)",
        monthly.clone(),
    )];
    let currency_labels: Vec<String> = CURRENCIES.iter().map(|c| c.to_string()).collect();
    let currency_series = vec![ChartSeries::new(
        "Collected",
        "var(--chart-teal)",
        by_currency,
    )];
    let labels: Vec<String> = MONTHS.iter().map(|m| m.to_string()).collect();
    let rankings: Vec<TableRowLite> = {
        let mut rows: Vec<(String, i64)> = Vec::new();
        for payment in ws.payments.iter().filter(|p| p.kind != "refund") {
            if let Some(row) = rows.iter_mut().find(|r| r.0 == payment.currency) {
                row.1 += payment.amount;
            } else {
                rows.push((payment.currency.clone(), payment.amount));
            }
        }
        rows.sort_by(|a, b| b.1.cmp(&a.1));
        rows.into_iter()
            .enumerate()
            .map(|(index, (currency, amount))| TableRowLite {
                rank: index + 1,
                label: currency.clone(),
                value: format_money(amount, &currency),
            })
            .collect()
    };
    let recent: Vec<Transaction> = ws
        .payments
        .iter()
        .take(8)
        .map(|p| Transaction {
            client: ws.client_name(&p.client_id),
            service: "Confirmed proposal".into(),
            department: "Finance".into(),
            department_color: "var(--chart-blue)".into(),
            amount: if p.kind == "refund" {
                -(p.amount as f64) / 100.0
            } else {
                p.amount as f64 / 100.0
            },
            date: p.at.clone(),
            status: if p.kind == "refund" {
                TxStatus::Refunded
            } else {
                TxStatus::Paid
            },
        })
        .collect();
    let work = DepartmentWork::finance(&ws);

    rsx! {
        section { class: "page page--finance",
            div { class: "page-header",
                h1 { class: "page-title", "Finance" }
                p { class: "page-sub", "Collections, outstanding invoices, refunds, and renewals." }
            }
            div { class: "stat-grid",
                for (id, title, value, change, icon, accent, data) in cards {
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
                on_view_all: move |_| { nav.push(Route::FinancePayments {}); },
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
