//! Week calendar used by the staff calendar and sales appointments.
//! Parents pass labeled events. The create form is the component's child,
//! shown in a popover when someone presses + or an empty hour.

use std::collections::BTreeMap;

use dioxus::prelude::*;

use crate::components::icons::{self, Icon};
use crate::components::scroll_area::{ScrollArea, ScrollAxis, ScrollTone};
use crate::state::TODAY;

const TIMEZONE: &str = "Asia/Manila GMT+8";
const WD: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
const WD_LONG: [&str; 7] = [
    "SUNDAY",
    "MONDAY",
    "TUESDAY",
    "WEDNESDAY",
    "THURSDAY",
    "FRIDAY",
    "SATURDAY",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const TONES: [&str; 5] = ["blue", "green", "purple", "peach", "pink"];
const AGENDA_LIMIT: usize = 8;

/// One event, already labeled for display. `date` is `YYYY-MM-DD`. Times are `HH:MM`.
#[derive(Clone, PartialEq)]
pub struct CalEvent {
    pub id: String,
    pub title: String,
    pub date: String,
    pub start: String,
    pub end: String,
    pub detail: String,
    /// Staff id this booking belongs to. Empty for the signed-in person's own row.
    pub officer: String,
    /// Stage accent: blue, purple, orange, teal, or red. Empty keeps a stable hash color.
    pub tone: String,
    /// Lead this block opens. Empty for other events.
    pub lead_id: String,
    /// Converted lead that an officer cannot open.
    pub locked: bool,
}

/// A case officer who is fully booked or marked absent on `date`.
#[derive(Clone, PartialEq)]
pub struct CalNotice {
    pub date: String,
    pub officer: String,
    pub name: String,
    /// `full` or `absent`.
    pub kind: String,
}

/// One hour after `start`, capped at 23:59 so the end stays on the same day.
pub fn hour_later(start: &str) -> String {
    let start_m = minutes(start);
    let end_m = (start_m + 60).min(23 * 60 + 59);
    let end_m = if end_m <= start_m {
        23 * 60 + 59
    } else {
        end_m
    };
    format!("{:02}:{:02}", end_m / 60, end_m % 60)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Day,
    Week,
    Month,
    Year,
}

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Mode::Day => "Day",
            Mode::Week => "Week",
            Mode::Month => "Month",
            Mode::Year => "Year",
        }
    }

    fn shift(self, cursor: Ymd, dir: i32) -> Ymd {
        match self {
            Mode::Day => cursor.add_days(dir),
            Mode::Week => cursor.add_days(dir * 7),
            Mode::Month => cursor.add_months(dir),
            Mode::Year => cursor.add_months(dir * 12),
        }
    }
}

const MODES: [Mode; 4] = [Mode::Day, Mode::Week, Mode::Month, Mode::Year];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Ymd {
    y: i32,
    m: u32,
    d: u32,
}

impl Ymd {
    fn parse(value: &str) -> Option<Ymd> {
        let mut parts = value.split('-');
        let y = parts.next()?.parse().ok()?;
        let m = parts.next()?.parse::<u32>().ok()?;
        let d = parts.next()?.parse::<u32>().ok()?;
        if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
            return None;
        }
        Some(Ymd { y, m, d })
    }

    fn key(self) -> String {
        format!("{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }

    fn slash(self) -> String {
        format!("{}/{}/{}", self.m, self.d, self.y)
    }

    fn month_title(self) -> String {
        format!("{} {}", MONTHS[(self.m - 1) as usize], self.y)
    }

    fn long_date(self) -> String {
        format!("{} {}", MONTHS[(self.m - 1) as usize], self.d)
    }

    /// Sunday is 0. 1970-01-01 was a Thursday.
    fn weekday(self) -> u32 {
        (days_from_civil(self.y, self.m, self.d) + 4).rem_euclid(7) as u32
    }

    fn start_of_week(self) -> Ymd {
        self.add_days(-(self.weekday() as i32))
    }

    fn add_days(self, n: i32) -> Ymd {
        Ymd::from_days(days_from_civil(self.y, self.m, self.d) + n)
    }

    fn add_months(self, delta: i32) -> Ymd {
        let idx = self.y * 12 + self.m as i32 - 1 + delta;
        let y = idx.div_euclid(12);
        let m = idx.rem_euclid(12) as u32 + 1;
        Ymd {
            y,
            m,
            d: self.d.min(days_in_month(y, m)),
        }
    }

    fn from_days(z: i32) -> Ymd {
        let (y, m, d) = civil_from_days(z);
        Ymd { y, m, d }
    }
}

fn is_leap(y: i32) -> bool {
    let y = y as i64;
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 30,
    }
}

/// Days since 1970-01-01. Howard Hinnant's civil algorithm.
fn days_from_civil(mut y: i32, m: u32, d: u32) -> i32 {
    y -= i32::from(m <= 2);
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = (y - era * 400) as u32;
    let mp = m as i32 + if m > 2 { -3 } else { 9 };
    let doy = ((153 * mp + 2) / 5 + d as i32 - 1) as u32;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i32 - 719468
}

fn civil_from_days(z: i32) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i32 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i32::from(m <= 2), m, d)
}

fn minutes(hhmm: &str) -> u32 {
    let mut parts = hhmm.split(':');
    let h: u32 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
        .min(23);
    let m: u32 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
        .min(59);
    h * 60 + m
}

fn hour_suffix(total: u32) -> (u32, u32, &'static str) {
    let h = total / 60;
    let m = total % 60;
    let (h12, suffix) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    };
    (h12, m, suffix)
}

/// Gutter labels: "7 AM", or "7:30 AM" when the hour is not on the hour.
fn fmt_minutes(total: u32) -> String {
    let (h12, m, suffix) = hour_suffix(total);
    if m == 0 {
        format!("{h12} {suffix}")
    } else {
        format!("{h12}:{m:02} {suffix}")
    }
}

/// Event times always keep the minutes, matching "9:00 AM".
fn fmt_clock(total: u32) -> String {
    let (h12, m, suffix) = hour_suffix(total);
    format!("{h12}:{m:02} {suffix}")
}

fn event_tone(event: &CalEvent) -> String {
    if event.tone.is_empty() {
        tone_of(&event.id).to_owned()
    } else {
        event.tone.clone()
    }
}

fn tone_of(id: &str) -> &'static str {
    let mut hash: u32 = 2_166_136_261;
    for byte in id.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(1_677_7619);
    }
    TONES[(hash as usize) % TONES.len()]
}

fn shift_month(ym: (i32, u32), delta: i32) -> (i32, u32) {
    let idx = ym.0 * 12 + ym.1 as i32 - 1 + delta;
    (idx.div_euclid(12), idx.rem_euclid(12) as u32 + 1)
}

#[derive(Clone)]
struct MiniVm {
    key: String,
    label: u32,
    class: String,
    dots: Vec<String>,
    ymd: Ymd,
}

#[derive(Clone)]
struct AgendaRowVm {
    key: String,
    tone: String,
    time: String,
    title: String,
    detail: String,
    lead_id: String,
}

#[derive(Clone)]
struct AgendaVm {
    key: String,
    label: String,
    when: String,
    ymd: Ymd,
    rows: Vec<AgendaRowVm>,
}

#[derive(Clone)]
struct SlotVm {
    key: String,
    date: String,
    start: String,
    label: String,
}

#[derive(Clone)]
struct BlockVm {
    key: String,
    tone: String,
    time: String,
    title: String,
    detail: String,
    style: String,
    lead_id: String,
    locked: bool,
}

#[derive(Clone)]
struct DayVm {
    key: String,
    head_class: String,
    col_class: String,
    weekday: String,
    number: String,
    /// `YYYY-MM-DD` this column belongs to. Distinct from `key` when the column is one officer.
    date: String,
    /// Officer chosen for this date. Empty shows the signed-in person's events.
    picked: String,
    /// Day view column for one officer. The header is their name, not a picker.
    officer_column: bool,
    absent: bool,
    slots: Vec<SlotVm>,
    blocks: Vec<BlockVm>,
}

#[derive(Clone)]
struct PillVm {
    key: String,
    tone: String,
    title: String,
    lead_id: String,
    locked: bool,
}

#[derive(Clone)]
struct MonthCellVm {
    key: String,
    class: String,
    label: u32,
    ymd: Ymd,
    pills: Vec<PillVm>,
    more: usize,
}

#[derive(Clone, Copy)]
struct Placed {
    col: usize,
    cols: usize,
}

fn index_events(events: &[CalEvent], needle: &str) -> BTreeMap<String, Vec<CalEvent>> {
    let mut map: BTreeMap<String, Vec<CalEvent>> = BTreeMap::new();
    for event in events {
        if Ymd::parse(&event.date).is_none() {
            continue;
        }
        if !needle.is_empty() {
            let title = event.title.to_ascii_lowercase();
            let detail = event.detail.to_ascii_lowercase();
            if !title.contains(needle) && !detail.contains(needle) {
                continue;
            }
        }
        map.entry(event.date.clone())
            .or_default()
            .push(event.clone());
    }
    for list in map.values_mut() {
        list.sort_by(|a, b| {
            minutes(&a.start)
                .cmp(&minutes(&b.start))
                .then(a.id.cmp(&b.id))
        });
    }
    map
}

fn month_cells(
    year: i32,
    month: u32,
    today: Ymd,
    cursor: Ymd,
    by_date: &BTreeMap<String, Vec<CalEvent>>,
    base_class: &str,
) -> Vec<MiniVm> {
    let first = Ymd {
        y: year,
        m: month,
        d: 1,
    };
    let mut day = first.add_days(-(first.weekday() as i32));
    let mut cells = Vec::with_capacity(42);
    for _ in 0..42 {
        let key = day.key();
        let dots = by_date.get(&key).map(|events| {
            events
                .iter()
                .take(3)
                .map(|event| event_tone(event))
                .collect()
        });
        let class = flag_class(
            base_class,
            &[
                ("is-out", day.m != month || day.y != year),
                ("is-today", day == today),
                ("is-cursor", day == cursor),
            ],
        );
        cells.push(MiniVm {
            key,
            label: day.d,
            class,
            dots: dots.unwrap_or_default(),
            ymd: day,
        });
        day = day.add_days(1);
    }
    cells
}

fn agenda_for(cursor: Ymd, today: Ymd, by_date: &BTreeMap<String, Vec<CalEvent>>) -> Vec<AgendaVm> {
    let mut out = Vec::new();
    let mut day = cursor;
    for _ in 0..120 {
        if let Some(events) = by_date.get(&day.key()) {
            let label = if day == today {
                "TODAY".to_owned()
            } else if day == today.add_days(1) {
                "TOMORROW".to_owned()
            } else {
                WD_LONG[day.weekday() as usize].to_owned()
            };
            let rows = events
                .iter()
                .map(|event| AgendaRowVm {
                    key: event.id.clone(),
                    tone: event_tone(event),
                    time: format!(
                        "{} – {}",
                        fmt_clock(minutes(&event.start)),
                        fmt_clock(minutes(&event.end))
                    ),
                    title: event.title.clone(),
                    detail: event.detail.clone(),
                    lead_id: if event.locked {
                        String::new()
                    } else {
                        event.lead_id.clone()
                    },
                })
                .collect();
            out.push(AgendaVm {
                key: day.key(),
                label,
                when: day.slash(),
                ymd: day,
                rows,
            });
            if out.len() == AGENDA_LIMIT {
                break;
            }
        }
        day = day.add_days(1);
    }
    out
}

fn grid_hours(events: &[CalEvent]) -> (u32, u32) {
    let mut start = 7u32;
    let mut end = 18u32;
    for event in events {
        let start_m = minutes(&event.start);
        let end_m = minutes(&event.end).max(start_m + 15);
        let s = start_m / 60;
        let e = (end_m + 59) / 60;
        if s < start {
            start = s;
        }
        if e > end {
            end = e.min(24);
        }
    }
    if end <= start {
        end = (start + 1).min(24);
    }
    (start, end)
}

fn place(events: &[CalEvent]) -> Vec<Placed> {
    let mut order: Vec<usize> = (0..events.len()).collect();
    order.sort_by(|&a, &b| {
        minutes(&events[a].start)
            .cmp(&minutes(&events[b].start))
            .then(minutes(&events[a].end).cmp(&minutes(&events[b].end)))
            .then(events[a].id.cmp(&events[b].id))
    });
    let mut placed = vec![Placed { col: 0, cols: 1 }; events.len()];
    let mut i = 0;
    while i < order.len() {
        let mut cluster_end = minutes(&events[order[i]].end);
        let mut j = i + 1;
        while j < order.len() && minutes(&events[order[j]].start) < cluster_end {
            cluster_end = cluster_end.max(minutes(&events[order[j]].end));
            j += 1;
        }
        let mut col_ends: Vec<u32> = Vec::new();
        let mut assigned = Vec::with_capacity(j - i);
        for &idx in &order[i..j] {
            let start = minutes(&events[idx].start);
            let end = minutes(&events[idx].end).max(start + 15);
            let col = col_ends.iter().position(|until| start >= *until);
            let col = if let Some(col) = col {
                col_ends[col] = end;
                col
            } else {
                col_ends.push(end);
                col_ends.len() - 1
            };
            assigned.push(col);
        }
        let cols = col_ends.len().max(1);
        for (offset, &idx) in order[i..j].iter().enumerate() {
            placed[idx] = Placed {
                col: assigned[offset],
                cols,
            };
        }
        i = j;
    }
    placed
}

fn time_days(mode: Mode, cursor: Ymd) -> Vec<Ymd> {
    match mode {
        Mode::Day => vec![cursor],
        Mode::Week => {
            let start = cursor.start_of_week();
            (0..7).map(|i| start.add_days(i)).collect()
        }
        Mode::Month | Mode::Year => Vec::new(),
    }
}

fn picked_officer<'a>(picks: &'a [(String, String)], date: &str) -> Option<&'a str> {
    picks
        .iter()
        .find(|(day, _)| day == date)
        .map(|(_, id)| id.as_str())
}

fn day_events(
    date: &str,
    own: &BTreeMap<String, Vec<CalEvent>>,
    roster: &BTreeMap<String, Vec<CalEvent>>,
    officer: Option<&str>,
) -> Vec<CalEvent> {
    match officer {
        Some(officer) => roster
            .get(date)
            .map(|list| {
                list.iter()
                    .filter(|event| event.officer == officer)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default(),
        None => own.get(date).cloned().unwrap_or_default(),
    }
}

fn officer_is_absent(
    date: &str,
    officer: Option<&str>,
    notices: &BTreeMap<String, Vec<CalNotice>>,
) -> bool {
    let Some(officer) = officer else {
        return false;
    };
    notices.get(date).is_some_and(|list| {
        list.iter()
            .any(|notice| notice.kind == "absent" && notice.officer == officer)
    })
}

fn event_blocks(events: &[CalEvent], origin: u32, span: f32) -> Vec<BlockVm> {
    let placed = place(events);
    events
        .iter()
        .zip(placed)
        .map(|(event, spot)| {
            let start_m = minutes(&event.start);
            let end_m = minutes(&event.end).max(start_m + 15);
            let top = (start_m.saturating_sub(origin) as f32) / span * 100.0;
            let height = ((end_m - start_m) as f32) / span * 100.0;
            let open = !event.lead_id.is_empty() && !event.locked;
            BlockVm {
                key: event.id.clone(),
                tone: event_tone(event),
                time: fmt_clock(start_m),
                title: event.title.clone(),
                detail: event.detail.clone(),
                style: format!(
                    "top: {top:.4}%; height: {height:.4}%; --cal-col: {}; --cal-cols: {};",
                    spot.col, spot.cols
                ),
                lead_id: if open {
                    event.lead_id.clone()
                } else {
                    String::new()
                },
                locked: event.locked,
            }
        })
        .collect()
}

fn hour_slots(day: Ymd, start_hour: u32, end_hour: u32, key_prefix: &str) -> Vec<SlotVm> {
    (start_hour..end_hour)
        .map(|hour| {
            let start = format!("{hour:02}:00");
            SlotVm {
                key: format!("{key_prefix}-{hour}"),
                date: day.key(),
                label: format!(
                    "Add an event on {} at {}",
                    day.long_date(),
                    fmt_minutes(hour * 60)
                ),
                start,
            }
        })
        .collect()
}

fn build_days(
    days: &[Ymd],
    by_date: &BTreeMap<String, Vec<CalEvent>>,
    roster: &BTreeMap<String, Vec<CalEvent>>,
    notices: &BTreeMap<String, Vec<CalNotice>>,
    picks: &[(String, String)],
    today: Ymd,
    cursor: Ymd,
    day_mode: bool,
    officer_columns: &[(String, String)],
    viewer: &str,
) -> (Vec<DayVm>, Vec<String>) {
    if day_mode && !officer_columns.is_empty() {
        let Some(day) = days.first().copied() else {
            return (Vec::new(), Vec::new());
        };
        let visible: Vec<CalEvent> = officer_columns
            .iter()
            .flat_map(|(id, _)| day_events(&day.key(), by_date, roster, Some(id)))
            .collect();
        let (start_hour, end_hour) = grid_hours(&visible);
        let origin = start_hour * 60;
        let span = ((end_hour - start_hour) * 60).max(1) as f32;
        let hours: Vec<String> = (start_hour..end_hour)
            .map(|hour| fmt_minutes(hour * 60))
            .collect();
        let columns = officer_columns
            .iter()
            .map(|(id, name)| {
                let absent = officer_is_absent(&day.key(), Some(id), notices);
                let events = day_events(&day.key(), by_date, roster, Some(id));
                DayVm {
                    key: format!("{}-{id}", day.key()),
                    head_class: flag_class(
                        "cal-weekday",
                        &[
                            ("is-today", day == today),
                            ("is-cursor", day == cursor),
                            ("is-absent", absent),
                            ("is-officer", true),
                        ],
                    ),
                    col_class: flag_class(
                        "cal-daycol",
                        &[
                            ("is-today", day == today),
                            ("is-cursor", day == cursor),
                            ("is-absent", absent),
                        ],
                    ),
                    weekday: name.clone(),
                    number: day.d.to_string(),
                    date: day.key(),
                    picked: id.clone(),
                    officer_column: true,
                    absent,
                    slots: hour_slots(day, start_hour, end_hour, &format!("{}-{id}", day.key())),
                    blocks: event_blocks(&events, origin, span),
                }
            })
            .collect();
        return (columns, hours);
    }
    let visible: Vec<CalEvent> = days
        .iter()
        .flat_map(|day| {
            day_events(
                &day.key(),
                by_date,
                roster,
                picked_officer(picks, &day.key()),
            )
        })
        .collect();
    let (start_hour, end_hour) = grid_hours(&visible);
    let origin = start_hour * 60;
    let span = ((end_hour - start_hour) * 60).max(1) as f32;
    let hours: Vec<String> = (start_hour..end_hour)
        .map(|h| fmt_minutes(h * 60))
        .collect();
    let mut columns = Vec::with_capacity(days.len());
    for day in days {
        let officer = picked_officer(picks, &day.key());
        let absent = match officer {
            Some(officer) => officer_is_absent(&day.key(), Some(officer), notices),
            None if !viewer.is_empty() => officer_is_absent(&day.key(), Some(viewer), notices),
            None => false,
        };
        let events = day_events(&day.key(), by_date, roster, officer);
        let slots = hour_slots(*day, start_hour, end_hour, &day.key());
        let weekday = if day_mode {
            WD_LONG[day.weekday() as usize]
        } else {
            WD[day.weekday() as usize]
        };
        columns.push(DayVm {
            key: day.key(),
            head_class: flag_class(
                "cal-weekday",
                &[
                    ("is-today", *day == today),
                    ("is-cursor", *day == cursor),
                    ("is-absent", absent),
                ],
            ),
            col_class: flag_class(
                "cal-daycol",
                &[
                    ("is-today", *day == today),
                    ("is-cursor", *day == cursor),
                    ("is-absent", absent),
                ],
            ),
            weekday: weekday.to_owned(),
            number: day.d.to_string(),
            date: day.key(),
            picked: officer.unwrap_or("").to_owned(),
            officer_column: false,
            absent,
            slots,
            blocks: event_blocks(&events, origin, span),
        });
    }
    (columns, hours)
}

fn build_month(
    cursor: Ymd,
    today: Ymd,
    by_date: &BTreeMap<String, Vec<CalEvent>>,
    roster: &BTreeMap<String, Vec<CalEvent>>,
    notices: &BTreeMap<String, Vec<CalNotice>>,
    picks: &[(String, String)],
) -> Vec<MonthCellVm> {
    let first = Ymd {
        y: cursor.y,
        m: cursor.m,
        d: 1,
    };
    let mut day = first.add_days(-(first.weekday() as i32));
    let mut cells = Vec::with_capacity(42);
    for _ in 0..42 {
        let key = day.key();
        let officer = picked_officer(picks, &key);
        let absent = officer_is_absent(&key, officer, notices);
        let events = day_events(&key, by_date, roster, officer);
        let pills: Vec<PillVm> = events
            .iter()
            .take(3)
            .map(|event| PillVm {
                key: event.id.clone(),
                tone: event_tone(event),
                title: event.title.clone(),
                lead_id: if event.locked {
                    String::new()
                } else {
                    event.lead_id.clone()
                },
                locked: event.locked,
            })
            .collect();
        let more = events.len().saturating_sub(pills.len());
        cells.push(MonthCellVm {
            key: key.clone(),
            class: flag_class(
                "cal-mcell",
                &[
                    ("is-out", day.m != cursor.m || day.y != cursor.y),
                    ("is-today", day == today),
                    ("is-cursor", day == cursor),
                    ("is-absent", absent),
                ],
            ),
            label: day.d,
            ymd: day,
            pills,
            more,
        });
        day = day.add_days(1);
    }
    cells
}

fn flag_class(base: &str, flags: &[(&str, bool)]) -> String {
    let mut class = String::from(base);
    for (name, on) in flags {
        if *on {
            class.push(' ');
            class.push_str(name);
        }
    }
    class
}

fn focus_day(
    mut cursor: Signal<Ymd>,
    mut mini: Signal<(i32, u32)>,
    day: Ymd,
    on_focus: &EventHandler<String>,
) {
    cursor.set(day);
    mini.set((day.y, day.m));
    on_focus.call(day.key());
}

#[component]
pub fn CalendarView(
    events: Vec<CalEvent>,
    composer_open: Signal<bool>,
    /// `Some(date, start)` when an empty hour is clicked. `None` when + is clicked.
    on_open: EventHandler<Option<(String, String)>>,
    /// `YYYY-MM-DD` of the day the cursor is on. Fires when that day changes.
    on_focus: EventHandler<String>,
    /// Case officer bookings an admin can show in a day column.
    roster: Vec<CalEvent>,
    /// Absences. Empty for everyone except an admin.
    notices: Vec<CalNotice>,
    /// Case officers an admin can mark absent. Empty hides the control.
    officers: Vec<(String, String)>,
    on_mark_absent: EventHandler<(String, String)>,
    on_clear_absent: EventHandler<(String, String)>,
    /// Opens a lead from its calendar block. Empty id is ignored by the caller.
    on_open_lead: EventHandler<String>,
    /// Signed-in officer, so their own column can show an absence.
    #[props(default)]
    viewer: String,
    /// View the calendar opens on: "day", "week", "month", or "year". Empty keeps Week.
    #[props(default)]
    initial_mode: String,
    /// `YYYY-MM-DD` the calendar opens on. Empty keeps today.
    #[props(default)]
    initial_date: String,
    children: Element,
) -> Element {
    let mut composer_open = composer_open;
    let today = Ymd::parse(&crate::leads_api::manila_today())
        .or_else(|| Ymd::parse(TODAY))
        .unwrap_or(Ymd {
            y: 2026,
            m: 12,
            d: 14,
        });
    let start = Ymd::parse(&initial_date).unwrap_or(today);
    let start_mode = match initial_mode.trim().to_ascii_lowercase().as_str() {
        "day" => Mode::Day,
        "month" => Mode::Month,
        "year" => Mode::Year,
        _ => Mode::Week,
    };
    let cursor = use_signal(move || start);
    let mut mini = use_signal(move || (start.y, start.m));
    let mut mode = use_signal(move || start_mode);
    let mut query = use_signal(String::new);
    let picks = use_signal(Vec::<(String, String)>::new);

    let mode_now = mode();
    let cursor_now = cursor();
    let mini_now = mini();
    let query_now = query();
    let picks_now = picks.read().clone();
    let needle = query_now.trim().to_ascii_lowercase();
    let by_date = index_events(&events, &needle);
    let by_roster = index_events(&roster, &needle);
    let mut notices_by_date: BTreeMap<String, Vec<CalNotice>> = BTreeMap::new();
    for notice in &notices {
        notices_by_date
            .entry(notice.date.clone())
            .or_default()
            .push(notice.clone());
    }
    let mini_title = Ymd {
        y: mini_now.0,
        m: mini_now.1,
        d: 1,
    }
    .month_title();
    let mini_days = month_cells(
        mini_now.0,
        mini_now.1,
        today,
        cursor_now,
        &by_date,
        "cal-mini-day",
    );
    let agenda_from = if needle.is_empty() {
        cursor_now
    } else {
        by_date
            .keys()
            .find_map(|key| Ymd::parse(key))
            .unwrap_or(cursor_now)
    };
    let agenda = agenda_for(agenda_from, today, &by_date);
    let empty_agenda = if needle.is_empty() {
        "Nothing scheduled."
    } else {
        "No matching events."
    };

    let board = match mode_now {
        Mode::Day | Mode::Week => {
            let days = time_days(mode_now, cursor_now);
            let officer_columns = if mode_now == Mode::Day {
                officers.clone()
            } else {
                Vec::new()
            };
            let (columns, hours) = build_days(
                &days,
                &by_date,
                &by_roster,
                &notices_by_date,
                &picks_now,
                today,
                cursor_now,
                mode_now == Mode::Day,
                &officer_columns,
                &viewer,
            );
            time_board(
                columns,
                hours,
                on_open.clone(),
                on_open_lead.clone(),
                composer_open,
                officers.clone(),
                picks,
                on_mark_absent.clone(),
                on_clear_absent.clone(),
            )
        }
        Mode::Month => month_board(
            build_month(
                cursor_now,
                today,
                &by_date,
                &by_roster,
                &notices_by_date,
                &picks_now,
            ),
            cursor,
            mini,
            mode,
            on_focus.clone(),
            on_open_lead.clone(),
        ),
        Mode::Year => {
            let months: Vec<(String, Vec<MiniVm>)> = (1..=12)
                .map(|month| {
                    let title = format!(
                        "{} {month_year}",
                        MONTHS[(month - 1) as usize],
                        month_year = cursor_now.y
                    );
                    let cells =
                        month_cells(cursor_now.y, month, today, cursor_now, &by_date, "cal-yday");
                    (title, cells)
                })
                .collect();
            year_board(months, cursor, mini, mode, on_focus.clone())
        }
    };

    rsx! {
        div { class: "cal",
            h1 { class: "visually-hidden", "Calendar" }
            if composer_open() {
                button {
                    class: "cal-scrim",
                    r#type: "button",
                    aria_label: "Close the event form",
                    onclick: move |_| composer_open.set(false),
                }
                div { class: "cal-popover",
                    div { class: "cal-popover-bar",
                        strong { "New event" }
                        button {
                            class: "cal-popover-close",
                            r#type: "button",
                            aria_label: "Close",
                            onclick: move |_| composer_open.set(false),
                            Icon { svg: icons::X, size: 16 }
                        }
                    }
                    ScrollArea {
                        class: "cal-popover-body".to_owned(),
                        {children}
                    }
                }
            }
            aside { class: "cal-side",
                div { class: "cal-mini",
                    button {
                        class: "cal-add",
                        r#type: "button",
                        aria_label: "Add event",
                        onclick: {
                            let on_open = on_open.clone();
                            move |_| {
                                on_open.call(None);
                                composer_open.set(true);
                            }
                        },
                        "+"
                    }
                    div { class: "cal-mini-head",
                        h2 { class: "cal-mini-title", "{mini_title}" }
                        div { class: "cal-mini-nav",
                            button {
                                class: "cal-icon-btn",
                                r#type: "button",
                                aria_label: "Previous month",
                                onclick: move |_| mini.set(shift_month(mini(), -1)),
                                "‹"
                            }
                            button {
                                class: "cal-icon-btn",
                                r#type: "button",
                                aria_label: "Next month",
                                onclick: move |_| mini.set(shift_month(mini(), 1)),
                                "›"
                            }
                        }
                    }
                    div { class: "cal-mini-grid",
                        for name in WD {
                            span { key: "wd-{name}", class: "cal-mini-wd", "{name}" }
                        }
                        for cell in mini_days {
                            button {
                                key: "{cell.key}",
                                class: "{cell.class}",
                                r#type: "button",
                                aria_label: "{cell.ymd.long_date()}",
                                aria_pressed: if cell.ymd == cursor() { "true" } else { "false" },
                                onclick: {
                                    let ymd = cell.ymd;
                                    let on_focus = on_focus.clone();
                                    move |_| focus_day(cursor, mini, ymd, &on_focus)
                                },
                                span { class: "cal-mini-num", "{cell.label}" }
                                span { class: "cal-dots",
                                    for (i, dot) in cell.dots.iter().enumerate() {
                                        span { key: "{cell.key}-dot-{i}", class: "cal-dot cal-dot-{dot}" }
                                    }
                                }
                            }
                        }
                    }
                }
                ScrollArea {
                    class: "cal-agenda".to_owned(),
                    tone: ScrollTone::Dark,
                    label: Some("Agenda".to_owned()),
                    if agenda.is_empty() {
                        p { class: "cal-agenda-empty", "{empty_agenda}" }
                    } else {
                        for group in agenda {
                            section { key: "{group.key}", class: "cal-agenda-day",
                                header { class: "cal-agenda-head",
                                    span { class: "cal-agenda-label", "{group.label}" }
                                    span { class: "cal-agenda-date", "{group.when}" }
                                }
                                for row in group.rows {
                                    button {
                                        key: "{row.key}",
                                        class: "cal-agenda-item",
                                        r#type: "button",
                                        onclick: {
                                            let ymd = group.ymd;
                                            let lead_id = row.lead_id.clone();
                                            let on_focus = on_focus.clone();
                                            let on_open_lead = on_open_lead.clone();
                                            move |_| {
                                                if !lead_id.is_empty() {
                                                    on_open_lead.call(lead_id.clone());
                                                } else {
                                                    focus_day(cursor, mini, ymd, &on_focus);
                                                    if matches!(mode(), Mode::Month | Mode::Year) {
                                                        mode.set(Mode::Week);
                                                    }
                                                }
                                            }
                                        },
                                        span { class: "cal-dot cal-dot-{row.tone}" }
                                        span { class: "cal-agenda-copy",
                                            span { class: "cal-agenda-time", "{row.time}" }
                                            span { class: "cal-agenda-title", "{row.title}" }
                                            if !row.detail.is_empty() {
                                                span { class: "cal-agenda-detail", "{row.detail}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "cal-main",
                div { class: "cal-toolbar",
                    div { class: "cal-nav",
                        button {
                            class: "cal-icon-btn cal-icon-btn-light",
                            r#type: "button",
                            aria_label: "Previous",
                            onclick: {
                                let on_focus = on_focus.clone();
                                move |_| {
                                    let next = mode().shift(cursor(), -1);
                                    focus_day(cursor, mini, next, &on_focus);
                                }
                            },
                            "‹"
                        }
                        button {
                            class: "cal-today",
                            r#type: "button",
                            onclick: {
                                let on_focus = on_focus.clone();
                                move |_| focus_day(cursor, mini, today, &on_focus)
                            },
                            "Today"
                        }
                        button {
                            class: "cal-icon-btn cal-icon-btn-light",
                            r#type: "button",
                            aria_label: "Next",
                            onclick: {
                                let on_focus = on_focus.clone();
                                move |_| {
                                    let next = mode().shift(cursor(), 1);
                                    focus_day(cursor, mini, next, &on_focus);
                                }
                            },
                            "›"
                        }
                    }
                    div { class: "cal-modes", role: "tablist", aria_label: "Calendar view",
                        for view in MODES {
                            button {
                                key: "{view.label()}",
                                class: if mode() == view { "cal-mode is-active" } else { "cal-mode" },
                                r#type: "button",
                                role: "tab",
                                aria_selected: if mode() == view { "true" } else { "false" },
                                onclick: move |_| mode.set(view),
                                "{view.label()}"
                            }
                        }
                    }
                    label { class: "cal-search",
                        Icon { svg: icons::SEARCH, size: 16 }
                        input {
                            placeholder: "Search",
                            value: "{query_now}",
                            aria_label: "Search events",
                            oninput: move |e: FormEvent| query.set(e.value()),
                        }
                    }
                    span { class: "cal-tz", "{TIMEZONE}" }
                }
                ScrollArea {
                    class: "cal-board".to_owned(),
                    axis: ScrollAxis::Both,
                    label: Some("Calendar".to_owned()),
                    {board}
                }
            }
        }
    }
}

fn time_board(
    days: Vec<DayVm>,
    hours: Vec<String>,
    on_open: EventHandler<Option<(String, String)>>,
    on_open_lead: EventHandler<String>,
    mut composer_open: Signal<bool>,
    officers: Vec<(String, String)>,
    mut picks: Signal<Vec<(String, String)>>,
    on_mark_absent: EventHandler<(String, String)>,
    on_clear_absent: EventHandler<(String, String)>,
) -> Element {
    let grid_style = format!("--cal-days: {}", days.len().max(1));
    let heads = days.clone();
    let right_hours = hours.clone();
    rsx! {
        div { class: "cal-sheet", style: "{grid_style}",
            div { class: "cal-head",
                div { class: "cal-gutter-spacer" }
                div { class: "cal-head-days",
                    for day in heads {
                        div { key: "head-{day.key}", class: "{day.head_class}",
                            span { class: "cal-weekday-name", "{day.weekday}" }
                            span { class: "cal-weekday-num", "{day.number}" }
                            if !officers.is_empty() {
                                div { class: "cal-notices",
                                    if !day.officer_column {
                                    select {
                                        class: "cal-absent-pick",
                                        aria_label: "Choose a case officer for {day.weekday} {day.number}",
                                        value: "{day.picked}",
                                        onchange: {
                                            let date = day.date.clone();
                                            let current = day.picked.clone();
                                            move |event: FormEvent| {
                                                let next = event.value();
                                                let mut list = picks();
                                                list.retain(|(day, _)| day != &date);
                                                if !next.is_empty() && next != current {
                                                    list.push((date.clone(), next));
                                                }
                                                picks.set(list);
                                            }
                                        },
                                        option { value: "", "Staff" }
                                        for (id, name) in officers.iter() {
                                            option { key: "{day.key}-{id}", value: "{id}", "{name}" }
                                        }
                                    }
                                    }
                                    if !day.picked.is_empty() {
                                        button {
                                            class: "cal-absent-toggle",
                                            r#type: "button",
                                            onclick: {
                                                let officer = day.picked.clone();
                                                let date = day.date.clone();
                                                let absent = day.absent;
                                                let on_mark_absent = on_mark_absent.clone();
                                                let on_clear_absent = on_clear_absent.clone();
                                                move |_| {
                                                    if absent {
                                                        on_clear_absent.call((officer.clone(), date.clone()));
                                                    } else {
                                                        on_mark_absent.call((officer.clone(), date.clone()));
                                                    }
                                                }
                                            },
                                            if day.absent { "Clear absence" } else { "Mark absent" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "cal-gutter-spacer" }
            }
            div { class: "cal-time",
                div { class: "cal-gutter",
                    for (i, label) in hours.iter().enumerate() {
                        div { key: "l-{i}", class: "cal-tick", "{label}" }
                    }
                }
                div { class: "cal-daycols",
                    for day in days {
                        div { key: "{day.key}", class: "{day.col_class}",
                            for slot in day.slots {
                                button {
                                    key: "{slot.key}",
                                    class: "cal-slot",
                                    r#type: "button",
                                    aria_label: "{slot.label}",
                                    onclick: {
                                        let on_open = on_open.clone();
                                        let date = slot.date.clone();
                                        let start = slot.start.clone();
                                        move |_| {
                                            on_open.call(Some((date.clone(), start.clone())));
                                            composer_open.set(true);
                                        }
                                    },
                                }
                            }
                            for block in day.blocks {
                                {
                                    let class = if block.locked {
                                        format!("cal-block cal-tone-{} is-locked", block.tone)
                                    } else if block.lead_id.is_empty() {
                                        format!("cal-block cal-tone-{}", block.tone)
                                    } else {
                                        format!("cal-block cal-tone-{} is-open", block.tone)
                                    };
                                    rsx! {
                                        div {
                                            key: "{block.key}",
                                            class: "{class}",
                                            style: "{block.style}",
                                            title: if block.locked { "Converted lead, read-only".to_owned() } else { block.title.clone() },
                                            onclick: {
                                                let lead_id = block.lead_id.clone();
                                                let on_open_lead = on_open_lead.clone();
                                                move |event: MouseEvent| {
                                                    event.stop_propagation();
                                                    if !lead_id.is_empty() {
                                                        on_open_lead.call(lead_id.clone());
                                                    }
                                                }
                                            },
                                            span { class: "cal-block-time", "{block.time}" }
                                            span { class: "cal-block-title", "{block.title}" }
                                            if !block.detail.is_empty() {
                                                span { class: "cal-block-detail", "{block.detail}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "cal-gutter cal-gutter-end",
                    for (i, label) in right_hours.iter().enumerate() {
                        div { key: "r-{i}", class: "cal-tick", "{label}" }
                    }
                }
            }
        }
    }
}

fn month_board(
    cells: Vec<MonthCellVm>,
    cursor: Signal<Ymd>,
    mini: Signal<(i32, u32)>,
    mut mode: Signal<Mode>,
    on_focus: EventHandler<String>,
    on_open_lead: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "cal-month",
            for name in WD {
                div { key: "mwd-{name}", class: "cal-month-wd", "{name}" }
            }
            for cell in cells {
                div {
                    key: "{cell.key}",
                    class: "{cell.class}",
                    button {
                        class: "cal-mcell-num",
                        r#type: "button",
                        aria_label: "{cell.ymd.long_date()}",
                        onclick: {
                            let ymd = cell.ymd;
                            let on_focus = on_focus.clone();
                            move |_| {
                                focus_day(cursor, mini, ymd, &on_focus);
                                mode.set(Mode::Day);
                            }
                        },
                        "{cell.label}"
                    }
                    for pill in cell.pills {
                        button {
                            key: "{pill.key}",
                            class: if pill.locked { "cal-pill cal-tone-{pill.tone} is-locked" } else { "cal-pill cal-tone-{pill.tone}" },
                            r#type: "button",
                            disabled: pill.lead_id.is_empty(),
                            title: if pill.locked { "Converted lead, read-only".to_owned() } else { pill.title.clone() },
                            onclick: {
                                let lead_id = pill.lead_id.clone();
                                let on_open_lead = on_open_lead.clone();
                                move |event: MouseEvent| {
                                    event.stop_propagation();
                                    if !lead_id.is_empty() {
                                        on_open_lead.call(lead_id.clone());
                                    }
                                }
                            },
                            "{pill.title}"
                        }
                    }
                    if cell.more > 0 {
                        span { class: "cal-more", "+{cell.more}" }
                    }
                }
            }
        }
    }
}

fn year_board(
    months: Vec<(String, Vec<MiniVm>)>,
    cursor: Signal<Ymd>,
    mini: Signal<(i32, u32)>,
    mut mode: Signal<Mode>,
    on_focus: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "cal-year",
            for (title, cells) in months {
                section { key: "{title}", class: "cal-year-month",
                    h3 { "{title}" }
                    div { class: "cal-year-grid",
                        for name in WD {
                            span { key: "{title}-{name}", class: "cal-year-wd", "{name}" }
                        }
                        for cell in cells {
                            button {
                                key: "{title}-{cell.key}",
                                class: "{cell.class}",
                                r#type: "button",
                                aria_label: "{cell.ymd.long_date()}",
                                onclick: {
                                    let ymd = cell.ymd;
                                    let on_focus = on_focus.clone();
                                    move |_| {
                                        focus_day(cursor, mini, ymd, &on_focus);
                                        mode.set(Mode::Month);
                                    }
                                },
                                span { class: "cal-year-num", "{cell.label}" }
                                span { class: "cal-dots",
                                    for (i, dot) in cell.dots.iter().enumerate() {
                                        span { key: "{cell.key}-{i}", class: "cal-dot cal-dot-{dot}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str, start: &str, end: &str) -> CalEvent {
        CalEvent {
            id: id.to_owned(),
            title: id.to_owned(),
            date: "2026-12-14".to_owned(),
            start: start.to_owned(),
            end: end.to_owned(),
            detail: String::new(),
            officer: String::new(),
            tone: String::new(),
            lead_id: String::new(),
            locked: false,
        }
    }

    #[test]
    fn known_weekdays() {
        assert_eq!(
            Ymd {
                y: 1970,
                m: 1,
                d: 1
            }
            .weekday(),
            4
        );
        let today = Ymd::parse("2026-12-14").unwrap();
        assert_eq!(today.weekday(), 1);
        assert_eq!(
            today.start_of_week(),
            Ymd {
                y: 2026,
                m: 12,
                d: 13
            }
        );
    }

    #[test]
    fn month_shift_clamps_the_day() {
        let day = Ymd {
            y: 2026,
            m: 1,
            d: 31,
        };
        assert_eq!(
            day.add_months(1),
            Ymd {
                y: 2026,
                m: 2,
                d: 28
            }
        );
        assert_eq!(
            day.add_months(12),
            Ymd {
                y: 2027,
                m: 1,
                d: 31
            }
        );
    }

    #[test]
    fn hour_later_rolls_forward() {
        assert_eq!(hour_later("09:00"), "10:00");
        assert_eq!(hour_later("23:30"), "23:59");
    }

    #[test]
    fn overlaps_share_columns() {
        let events = vec![
            sample("a", "09:00", "10:00"),
            sample("b", "09:30", "11:00"),
            sample("c", "10:00", "11:00"),
        ];
        let placed = place(&events);
        assert_eq!(placed[0].col, 0);
        assert_eq!(placed[1].col, 1);
        assert_eq!(placed[2].col, 0);
        assert_eq!(placed[0].cols, 2);
    }
}
