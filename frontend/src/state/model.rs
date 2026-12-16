use serde::{Deserialize, Serialize};

pub const TODAY: &str = "2026-12-14";
pub const PAGE_SIZE: usize = 50;
pub const APPROVAL_DISCOUNT: u32 = 15;
pub const APPROVAL_PRICE: i64 = 15_000_000;

pub const SCHEDULES: &[&str] = &[
    "Mon 09:00",
    "Tue 11:00",
    "Wed 14:00",
    "Thu 16:00",
    "Fri 10:00",
];
pub const CURRENCIES: &[&str] = &["PHP", "CAD", "EUR", "USD", "SGD"];
pub const LEAD_STAGES: &[&str] = &["New", "Contacted", "Qualified", "Converted", "Lost"];
pub const CLIENT_STAGES: &[&str] = &[
    "Intake",
    "Document collection",
    "Application",
    "Visa",
    "Completed",
];
pub const CONTRACT_KINDS: &[(&str, &str)] = &[
    ("initial_consultation", "Initial consultation"),
    ("moa_education", "MOA education services"),
    ("moa_generic", "MOA generic services"),
    ("retainer", "Retainer"),
];
pub const CHANNELS: &[&str] = &["whatsapp", "messenger", "email", "sms"];
pub const PROPOSAL_TEMPLATES: &[&str] = &["Study program", "Other services", "Retainer"];
/// Folio shown in the client portal until client login stores a session.
pub const PORTAL_CLIENT_ID: &str = "CL-0008";
/// Documents dated on or before this count as expiring on the portal dashboard.
pub const PORTAL_EXPIRY_CUTOFF: &str = "2027-03-14";

pub fn contract_label(kind: &str) -> &str {
    CONTRACT_KINDS
        .iter()
        .find(|(code, _)| *code == kind)
        .map(|(_, label)| *label)
        .unwrap_or(kind)
}

pub fn format_money(minor: i64, currency: &str) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let minor = minor.abs();
    format!("{sign}{currency} {}.{:02}", minor / 100, minor % 100)
}

pub fn parse_money(text: &str) -> Option<i64> {
    let text = text.trim().replace(',', "");
    if text.is_empty() {
        return None;
    }
    let value: f64 = text.parse().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    Some((value * 100.0).round() as i64)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Comment {
    pub id: String,
    pub author: String,
    pub body: String,
    pub at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Reassignment {
    pub id: String,
    pub from_officer: String,
    pub to_officer: String,
    pub reason: String,
    pub at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Engagement {
    pub id: String,
    pub kind: String,
    pub note: String,
    pub at: String,
    pub by: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Lead {
    pub id: String,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    pub source: String,
    pub interest: String,
    pub stage: String,
    pub fsw: bool,
    pub form_id: Option<String>,
    pub assigned_to: String,
    pub schedule: String,
    pub score: u32,
    pub client_id: Option<String>,
    pub comments: Vec<Comment>,
    pub history: Vec<Reassignment>,
    pub engagements: Vec<Engagement>,
    pub created_on: String,
}

impl Lead {
    pub fn name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MarketingEvent {
    pub id: String,
    pub name: String,
    pub when: String,
    pub place: String,
    pub registrations: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WebForm {
    pub id: String,
    pub name: String,
    pub source: String,
    pub captures: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Client {
    pub id: String,
    pub lead_id: Option<String>,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub stage: String,
    pub admission_officer: String,
    pub processing_officer: String,
    pub case_officer: String,
    pub endorsed_finance: bool,
    pub endorsed_documentation: bool,
    pub notes: Vec<Comment>,
    pub engagements: Vec<Engagement>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ProposalItem {
    pub name: String,
    pub amount: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ProposalVersion {
    pub version: u32,
    pub note: String,
    pub at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Proposal {
    pub id: String,
    pub client_id: String,
    pub title: String,
    pub template: String,
    pub status: String,
    pub currency: String,
    pub price: i64,
    pub discount_pct: u32,
    pub items: Vec<ProposalItem>,
    pub versions: Vec<ProposalVersion>,
    pub comments: Vec<Comment>,
    pub signature: String,
    pub approvals_needed: u8,
    pub approvals_done: u8,
    pub confirmed: bool,
}

impl Proposal {
    pub fn sync_policy(&mut self) {
        self.approvals_needed =
            if self.discount_pct >= APPROVAL_DISCOUNT || self.price >= APPROVAL_PRICE {
                2
            } else {
                1
            };
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Contract {
    pub id: String,
    pub client_id: String,
    pub proposal_id: String,
    pub kind: String,
    pub title: String,
    pub status: String,
    pub currency: String,
    pub amount: i64,
    pub starts: String,
    pub expires: String,
    pub renewal_alert: bool,
    pub confirmed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Invoice {
    pub id: String,
    pub client_id: String,
    pub proposal_id: String,
    pub currency: String,
    pub total: i64,
    pub paid: i64,
    pub status: String,
    pub reminder: String,
    pub stripe: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Payment {
    pub id: String,
    pub invoice_id: String,
    pub client_id: String,
    pub currency: String,
    pub amount: i64,
    pub kind: String,
    pub at: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AccessLog {
    pub at: String,
    pub by: String,
    pub action: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Document {
    pub id: String,
    pub client_id: String,
    pub name: String,
    pub kind: String,
    pub expires: String,
    pub status: String,
    pub access: Vec<AccessLog>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub due: String,
    pub done: bool,
    pub scope: String,
    pub link_kind: String,
    pub link_id: String,
    pub owner: String,
    pub kind: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CalendarItem {
    pub id: String,
    pub title: String,
    pub date: String,
    pub start: String,
    pub end: String,
    pub officer: String,
    pub client_id: String,
    pub kind: String,
}

/// A case officer marked out for one date. Set by an admin.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Absence {
    pub officer: String,
    pub date: String,
}

const WORK_START: u32 = 8 * 60;
const WORK_END: u32 = 17 * 60;
const OPENING: u32 = 30;

fn clock_minutes(hhmm: &str) -> u32 {
    let mut parts = hhmm.split(':');
    let hours: u32 = parts
        .next()
        .and_then(|part| part.parse().ok())
        .unwrap_or(0)
        .min(23);
    let minutes: u32 = parts
        .next()
        .and_then(|part| part.parse().ok())
        .unwrap_or(0)
        .min(59);
    hours * 60 + minutes
}

/// True when `officer` has no 30-minute opening left between 08:00 and 17:00.
/// Rows with an empty officer are ignored.
fn schedule_is_full(items: &[CalendarItem], officer: &str, date: &str) -> bool {
    if officer.is_empty() {
        return false;
    }
    let mut spans: Vec<(u32, u32)> = items
        .iter()
        .filter(|item| item.officer == officer && item.date == date)
        .filter_map(|item| {
            let start = clock_minutes(&item.start).max(WORK_START);
            let end = clock_minutes(&item.end).min(WORK_END);
            (end > start).then_some((start, end))
        })
        .collect();
    if spans.is_empty() {
        return false;
    }
    spans.sort_by_key(|span| span.0);
    let mut merged: Vec<(u32, u32)> = Vec::new();
    for (start, end) in spans {
        if let Some(last) = merged.last_mut() {
            if start <= last.1 {
                last.1 = last.1.max(end);
                continue;
            }
        }
        merged.push((start, end));
    }
    let mut cursor = WORK_START;
    for (start, end) in merged {
        if start.saturating_sub(cursor) >= OPENING {
            return false;
        }
        cursor = cursor.max(end);
    }
    WORK_END.saturating_sub(cursor) < OPENING
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub body: String,
    pub read: bool,
    pub at: String,
    /// Set when the notice is for one client. Staff lists still show every row.
    pub client_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChatMessage {
    pub id: String,
    pub channel: String,
    pub body: String,
    pub from_client: bool,
    pub at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChatThread {
    pub id: String,
    pub client_id: String,
    pub channel: String,
    pub messages: Vec<ChatMessage>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StaffUser {
    pub id: String,
    pub name: String,
    pub email: String,
    pub roles: Vec<String>,
    pub departments: Vec<String>,
    pub branch: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MasterItem {
    pub id: String,
    pub list: String,
    pub name: String,
    pub code: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PackageService {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub price: i64,
    pub currency: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SchoolProgram {
    pub id: String,
    pub school: String,
    pub program: String,
    pub country: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AuditEntry {
    pub id: String,
    pub at: String,
    pub actor: String,
    pub action: String,
    pub target: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "record")]
pub enum ArchiveBody {
    Lead(Lead),
    Client(Client),
    Proposal(Proposal),
    Contract(Contract),
    Invoice(Invoice),
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArchivedRecord {
    pub id: String,
    pub label: String,
    pub reason: String,
    pub at: String,
    pub body: ArchiveBody,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WorkflowRule {
    pub id: String,
    pub name: String,
    pub condition: String,
    pub action: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ApiKey {
    pub id: String,
    pub name: String,
    pub token: String,
    pub created: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ErrorReport {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub sms: String,
    pub at: String,
    pub count: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BackupRun {
    pub id: String,
    pub at: String,
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Workspace {
    pub leads: Vec<Lead>,
    pub events: Vec<MarketingEvent>,
    pub forms: Vec<WebForm>,
    pub clients: Vec<Client>,
    pub proposals: Vec<Proposal>,
    pub contracts: Vec<Contract>,
    pub invoices: Vec<Invoice>,
    pub payments: Vec<Payment>,
    pub documents: Vec<Document>,
    pub tasks: Vec<Task>,
    pub calendar: Vec<CalendarItem>,
    /// Case officers marked out. Missing on workspaces saved before absences existed.
    #[serde(default)]
    pub absences: Vec<Absence>,
    pub notifications: Vec<Notification>,
    pub threads: Vec<ChatThread>,
    pub staff: Vec<StaffUser>,
    pub master: Vec<MasterItem>,
    pub catalog: Vec<PackageService>,
    pub schools: Vec<SchoolProgram>,
    pub audit: Vec<AuditEntry>,
    pub archive: Vec<ArchivedRecord>,
    pub workflows: Vec<WorkflowRule>,
    pub api_keys: Vec<ApiKey>,
    pub errors: Vec<ErrorReport>,
    pub backups: Vec<BackupRun>,
    pub mfa_enrolled: bool,
    pub seq: u64,
}

impl Workspace {
    pub fn alloc(&mut self, prefix: &str) -> String {
        self.seq += 1;
        format!("{prefix}-{}", self.seq)
    }

    pub fn audit(&mut self, action: &str, target: &str) {
        let id = self.alloc("AU");
        self.audit.insert(
            0,
            AuditEntry {
                id,
                at: TODAY.to_owned(),
                actor: "You".to_owned(),
                action: action.to_owned(),
                target: target.to_owned(),
            },
        );
    }

    pub fn notify(&mut self, title: &str, body: &str) {
        let id = self.alloc("NT");
        self.notifications.insert(
            0,
            Notification {
                id,
                title: title.to_owned(),
                body: body.to_owned(),
                read: false,
                at: TODAY.to_owned(),
                client_id: None,
            },
        );
    }

    pub fn notify_client(&mut self, client_id: &str, title: &str, body: &str) {
        let id = self.alloc("NT");
        self.notifications.insert(
            0,
            Notification {
                id,
                title: title.to_owned(),
                body: body.to_owned(),
                read: false,
                at: TODAY.to_owned(),
                client_id: Some(client_id.to_owned()),
            },
        );
    }

    /// True when `officer` has no 30-minute opening left between 08:00 and 17:00.
    pub fn officer_is_full(&self, officer: &str, date: &str) -> bool {
        schedule_is_full(&self.calendar, officer, date)
    }

    pub fn is_absent(&self, officer: &str, date: &str) -> bool {
        self.absences
            .iter()
            .any(|row| row.officer == officer && row.date == date)
    }

    pub fn mark_absent(&mut self, officer: &str, date: &str) {
        if officer.is_empty() || date.is_empty() || self.is_absent(officer, date) {
            return;
        }
        self.absences.push(Absence {
            officer: officer.to_owned(),
            date: date.to_owned(),
        });
        self.audit("changed", &format!("marked {officer} absent on {date}"));
    }

    pub fn clear_absent(&mut self, officer: &str, date: &str) {
        let before = self.absences.len();
        self.absences
            .retain(|row| row.officer != officer || row.date != date);
        if self.absences.len() != before {
            self.audit(
                "changed",
                &format!("cleared absence for {officer} on {date}"),
            );
        }
    }

    pub fn staff_name(&self, id: &str) -> String {
        self.staff
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| {
                if id.is_empty() {
                    "Unassigned".to_owned()
                } else {
                    id.to_owned()
                }
            })
    }

    pub fn people(&self, role: &str) -> Vec<(String, String)> {
        self.staff
            .iter()
            .filter(|s| s.roles.iter().any(|r| r == role))
            .map(|s| (s.id.clone(), s.name.clone()))
            .collect()
    }

    pub fn portal_client(&self) -> Option<&Client> {
        self.clients
            .iter()
            .find(|client| client.id == PORTAL_CLIENT_ID)
    }

    pub fn client_name(&self, id: &str) -> String {
        self.clients
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| id.to_owned())
    }

    pub fn find_lead_dupes(&self, email: &str, phone: &str, except: Option<&str>) -> Vec<String> {
        let email = email.trim().to_ascii_lowercase();
        let phone = phone.trim();
        self.leads
            .iter()
            .filter(|lead| {
                except != Some(lead.id.as_str())
                    && ((!email.is_empty() && lead.email.eq_ignore_ascii_case(&email))
                        || (!phone.is_empty() && lead.phone == phone))
            })
            .map(|lead| format!("{} ({})", lead.name(), lead.id))
            .collect()
    }

    pub fn add_task(
        &mut self,
        title: String,
        scope: &str,
        link_kind: &str,
        link_id: &str,
        due: &str,
        owner: &str,
        kind: &str,
    ) -> String {
        let id = self.alloc("TK");
        self.tasks.insert(
            0,
            Task {
                id: id.clone(),
                title,
                due: due.to_owned(),
                done: false,
                scope: scope.to_owned(),
                link_kind: link_kind.to_owned(),
                link_id: link_id.to_owned(),
                owner: owner.to_owned(),
                kind: kind.to_owned(),
            },
        );
        id
    }

    pub fn convert_lead(&mut self, lead_id: &str) -> Result<String, String> {
        let lead = self
            .leads
            .iter()
            .find(|l| l.id == lead_id)
            .cloned()
            .ok_or_else(|| "Lead not found.".to_owned())?;
        if let Some(id) = &lead.client_id {
            if self.clients.iter().any(|c| c.id == *id) {
                return Ok(id.clone());
            }
        }
        let id = self.alloc("CL");
        let name = lead.name();
        self.clients.insert(
            0,
            Client {
                id: id.clone(),
                lead_id: Some(lead.id.clone()),
                name: name.clone(),
                email: lead.email.clone(),
                phone: lead.phone.clone(),
                stage: "Intake".to_owned(),
                admission_officer: String::new(),
                processing_officer: String::new(),
                case_officer: lead.assigned_to.clone(),
                endorsed_finance: false,
                endorsed_documentation: false,
                notes: Vec::new(),
                engagements: lead.engagements.clone(),
            },
        );
        if let Some(row) = self.leads.iter_mut().find(|l| l.id == lead_id) {
            row.stage = "Converted".to_owned();
            row.client_id = Some(id.clone());
        }
        self.audit("changed", &format!("converted {lead_id} to {id}"));
        self.notify("Lead converted", &format!("{name} is now client {id}"));
        Ok(id)
    }

    pub fn endorse_client(&mut self, client_id: &str) -> Result<(), String> {
        let confirmed = self
            .proposals
            .iter()
            .any(|p| p.client_id == client_id && p.confirmed);
        if !confirmed {
            return Err("Confirm a proposal before endorsing this client.".to_owned());
        }
        let name = self.client_name(client_id);
        let client = self
            .clients
            .iter_mut()
            .find(|c| c.id == client_id)
            .ok_or_else(|| "Client not found.".to_owned())?;
        client.endorsed_finance = true;
        client.endorsed_documentation = true;
        let note_id = format!("NT-{}", client.notes.len() + 1);
        client.notes.insert(
            0,
            Comment {
                id: note_id,
                author: "You".to_owned(),
                body: "Endorsed to Finance and Documentation.".to_owned(),
                at: TODAY.to_owned(),
            },
        );
        self.audit("changed", &format!("endorsed {client_id}"));
        self.notify(
            "Client endorsed",
            &format!("{name} was endorsed to Finance and Documentation."),
        );
        Ok(())
    }

    pub fn mark_proposal(&mut self, id: &str, status: &str) -> Result<(), String> {
        let client_id;
        let currency;
        let price;
        let title;
        {
            let proposal = self
                .proposals
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or_else(|| "Proposal not found.".to_owned())?;
            if status == "approved" && proposal.approvals_done < proposal.approvals_needed {
                return Err("This proposal still needs approval.".to_owned());
            }
            proposal.status = status.to_owned();
            if status == "confirmed" {
                proposal.confirmed = true;
            }
            client_id = proposal.client_id.clone();
            currency = proposal.currency.clone();
            price = proposal.price;
            title = proposal.title.clone();
        }
        if status == "sent" || status == "viewed" {
            let task_title = format!("Follow up after proposal {status}: {title}");
            let exists = self
                .tasks
                .iter()
                .any(|t| t.link_kind == "proposal" && t.link_id == id && t.title == task_title);
            if !exists {
                self.add_task(
                    task_title,
                    "team",
                    "proposal",
                    id,
                    "2026-12-21",
                    "ST-0003",
                    "follow_up",
                );
                self.notify(
                    "Follow-up created",
                    &format!("A team task was added because a proposal was {status}."),
                );
            }
        }
        if status == "confirmed" && !self.invoices.iter().any(|i| i.proposal_id == id) {
            let invoice_id = self.alloc("IN");
            self.invoices.insert(
                0,
                Invoice {
                    id: invoice_id,
                    client_id,
                    proposal_id: id.to_owned(),
                    currency,
                    total: price,
                    paid: 0,
                    status: "open".to_owned(),
                    reminder: String::new(),
                    stripe: "none".to_owned(),
                },
            );
        }
        self.audit("changed", &format!("proposal {id} {status}"));
        Ok(())
    }

    pub fn approve_proposal(&mut self, id: &str) -> Result<String, String> {
        let message = {
            let proposal = self
                .proposals
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or_else(|| "Proposal not found.".to_owned())?;
            if proposal.status == "rejected" {
                return Err("Start a new version before approving a rejected proposal.".to_owned());
            }
            proposal.approvals_done = proposal.approvals_done.saturating_add(1);
            if proposal.approvals_done >= proposal.approvals_needed {
                proposal.status = "approved".to_owned();
                "Approved.".to_owned()
            } else {
                proposal.status = "pending".to_owned();
                "First approval recorded. A second approval is required because of the price or discount.".to_owned()
            }
        };
        self.audit("changed", &format!("approved proposal {id}"));
        Ok(message)
    }

    pub fn reject_proposal(&mut self, id: &str) -> Result<(), String> {
        let proposal = self
            .proposals
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| "Proposal not found.".to_owned())?;
        proposal.status = "rejected".to_owned();
        self.audit("changed", &format!("rejected proposal {id}"));
        Ok(())
    }

    fn proposal_confirmed(&self, proposal_id: &str) -> bool {
        self.proposals
            .iter()
            .any(|p| p.id == proposal_id && p.confirmed)
    }

    pub fn record_payment(
        &mut self,
        invoice_id: &str,
        amount: i64,
        note: &str,
    ) -> Result<(), String> {
        if amount <= 0 {
            return Err("Enter an amount greater than zero.".to_owned());
        }
        let invoice = self
            .invoices
            .iter()
            .find(|i| i.id == invoice_id)
            .ok_or_else(|| "Invoice not found.".to_owned())?;
        if !self.proposal_confirmed(&invoice.proposal_id) {
            return Err("Payments are only for confirmed proposals.".to_owned());
        }
        let currency = invoice.currency.clone();
        let client_id = invoice.client_id.clone();
        let id = self.alloc("PM");
        self.payments.insert(
            0,
            Payment {
                id,
                invoice_id: invoice_id.to_owned(),
                client_id,
                currency,
                amount,
                kind: "payment".to_owned(),
                at: TODAY.to_owned(),
                note: note.to_owned(),
            },
        );
        if let Some(inv) = self.invoices.iter_mut().find(|i| i.id == invoice_id) {
            inv.paid += amount;
            inv.stripe = if inv.stripe == "failed" {
                "none".to_owned()
            } else {
                inv.stripe.clone()
            };
            inv.status = if inv.paid >= inv.total {
                "paid".to_owned()
            } else {
                "partial".to_owned()
            };
        }
        self.audit("changed", &format!("payment on {invoice_id}"));
        Ok(())
    }

    pub fn refund_payment(
        &mut self,
        invoice_id: &str,
        amount: i64,
        note: &str,
    ) -> Result<(), String> {
        if amount <= 0 {
            return Err("Enter an amount greater than zero.".to_owned());
        }
        let invoice = self
            .invoices
            .iter()
            .find(|i| i.id == invoice_id)
            .cloned()
            .ok_or_else(|| "Invoice not found.".to_owned())?;
        if amount > invoice.paid {
            return Err("Refund cannot exceed the amount paid.".to_owned());
        }
        let id = self.alloc("PM");
        self.payments.insert(
            0,
            Payment {
                id,
                invoice_id: invoice_id.to_owned(),
                client_id: invoice.client_id,
                currency: invoice.currency,
                amount,
                kind: "refund".to_owned(),
                at: TODAY.to_owned(),
                note: note.to_owned(),
            },
        );
        if let Some(inv) = self.invoices.iter_mut().find(|i| i.id == invoice_id) {
            inv.paid -= amount;
            inv.status = if inv.paid <= 0 {
                "refunded".to_owned()
            } else {
                "partial".to_owned()
            };
        }
        self.audit("changed", &format!("refund on {invoice_id}"));
        Ok(())
    }

    pub fn stripe_checkout(&mut self, invoice_id: &str, success: bool) -> Result<String, String> {
        let due = {
            let invoice = self
                .invoices
                .iter()
                .find(|i| i.id == invoice_id)
                .ok_or_else(|| "Invoice not found.".to_owned())?;
            if !self.proposal_confirmed(&invoice.proposal_id) {
                return Err("Payments are only for confirmed proposals.".to_owned());
            }
            invoice.total - invoice.paid
        };
        if success {
            if due > 0 {
                self.record_payment(invoice_id, due, "Stripe checkout")?;
            }
            if let Some(inv) = self.invoices.iter_mut().find(|i| i.id == invoice_id) {
                inv.stripe = "paid".to_owned();
            }
            Ok("Stripe marked this invoice paid. No card was charged.".to_owned())
        } else {
            if let Some(inv) = self.invoices.iter_mut().find(|i| i.id == invoice_id) {
                inv.stripe = "failed".to_owned();
            }
            self.notify(
                "Stripe payment failed",
                &format!("Invoice {invoice_id} was not paid."),
            );
            Ok("Stripe marked this invoice failed. No card was charged.".to_owned())
        }
    }

    pub fn book_appointment(&mut self, item: CalendarItem) -> Result<(), String> {
        if item.start >= item.end {
            return Err("The end time must be after the start time.".to_owned());
        }
        if !item.officer.is_empty()
            && self.calendar.iter().any(|other| {
                other.officer == item.officer
                    && other.date == item.date
                    && item.start < other.end
                    && item.end > other.start
            })
        {
            return Err("That time is already booked.".to_owned());
        }
        self.calendar.insert(0, item);
        self.audit("changed", "booked an appointment");
        Ok(())
    }

    pub fn advance_document(&mut self, id: &str) -> Result<String, String> {
        let status = {
            let doc = self
                .documents
                .iter_mut()
                .find(|d| d.id == id)
                .ok_or_else(|| "Document not found.".to_owned())?;
            doc.status = match doc.status.as_str() {
                "compressing" => "encrypting".to_owned(),
                "encrypting" | "stored" => "stored".to_owned(),
                _ => "compressing".to_owned(),
            };
            doc.status.clone()
        };
        self.audit("changed", &format!("document {id} {status}"));
        Ok(status)
    }

    pub fn download_document(&mut self, id: &str) -> Result<String, String> {
        let name = {
            let doc = self
                .documents
                .iter_mut()
                .find(|d| d.id == id)
                .ok_or_else(|| "Document not found.".to_owned())?;
            if doc.status != "stored" {
                return Err("Finish compress, encrypt, and store before downloading.".to_owned());
            }
            doc.access.insert(
                0,
                AccessLog {
                    at: TODAY.to_owned(),
                    by: "You".to_owned(),
                    action: "downloaded".to_owned(),
                },
            );
            doc.name.clone()
        };
        self.audit("downloaded", &format!("document {id}"));
        Ok(format!(
            "Watermarked link for {name} expires in 15 minutes."
        ))
    }

    pub fn register_lead(&mut self, event_id: &str, lead_id: &str) -> Result<(), String> {
        let event = self
            .events
            .iter_mut()
            .find(|e| e.id == event_id)
            .ok_or_else(|| "Event not found.".to_owned())?;
        if event.registrations.iter().any(|id| id == lead_id) {
            return Err("This lead is already registered.".to_owned());
        }
        event.registrations.push(lead_id.to_owned());
        self.audit("changed", &format!("registered {lead_id} for {event_id}"));
        Ok(())
    }

    pub fn import_leads_csv(&mut self, csv: &str) -> (usize, usize) {
        let mut added = 0;
        let mut skipped = 0;
        for (index, line) in csv.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if index == 0 && line.to_ascii_lowercase().contains("email") {
                continue;
            }
            let cols: Vec<String> = line
                .split(',')
                .map(|c| c.trim().trim_matches('"').to_owned())
                .collect();
            if cols.len() < 4 {
                skipped += 1;
                continue;
            }
            let email = cols[2].clone();
            let phone = cols[3].clone();
            if !self.find_lead_dupes(&email, &phone, None).is_empty() {
                skipped += 1;
                continue;
            }
            let id = self.alloc("LD");
            self.leads.insert(
                0,
                Lead {
                    id,
                    first_name: cols[0].clone(),
                    last_name: cols[1].clone(),
                    email,
                    phone,
                    source: cols
                        .get(4)
                        .cloned()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Import".to_owned()),
                    interest: cols
                        .get(5)
                        .cloned()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Student Visa".to_owned()),
                    stage: "New".to_owned(),
                    fsw: false,
                    form_id: None,
                    assigned_to: String::new(),
                    schedule: String::new(),
                    score: 10,
                    client_id: None,
                    comments: Vec::new(),
                    history: Vec::new(),
                    engagements: Vec::new(),
                    created_on: TODAY.to_owned(),
                },
            );
            added += 1;
        }
        self.audit("changed", &format!("imported {added} leads"));
        (added, skipped)
    }

    pub fn archive_record(&mut self, kind: &str, id: &str, reason: &str) -> Result<(), String> {
        let (label, body) = match kind {
            "lead" => {
                let pos = self
                    .leads
                    .iter()
                    .position(|r| r.id == id)
                    .ok_or_else(|| "Lead not found.".to_owned())?;
                let lead = self.leads.remove(pos);
                (lead.name(), ArchiveBody::Lead(lead))
            }
            "client" => {
                let pos = self
                    .clients
                    .iter()
                    .position(|r| r.id == id)
                    .ok_or_else(|| "Client not found.".to_owned())?;
                let client = self.clients.remove(pos);
                (client.name.clone(), ArchiveBody::Client(client))
            }
            "proposal" => {
                let pos = self
                    .proposals
                    .iter()
                    .position(|r| r.id == id)
                    .ok_or_else(|| "Proposal not found.".to_owned())?;
                let proposal = self.proposals.remove(pos);
                (proposal.title.clone(), ArchiveBody::Proposal(proposal))
            }
            "contract" => {
                let pos = self
                    .contracts
                    .iter()
                    .position(|r| r.id == id)
                    .ok_or_else(|| "Contract not found.".to_owned())?;
                let contract = self.contracts.remove(pos);
                (contract.title.clone(), ArchiveBody::Contract(contract))
            }
            "invoice" => {
                let pos = self
                    .invoices
                    .iter()
                    .position(|r| r.id == id)
                    .ok_or_else(|| "Invoice not found.".to_owned())?;
                let invoice = self.invoices.remove(pos);
                (invoice.id.clone(), ArchiveBody::Invoice(invoice))
            }
            _ => return Err("This record cannot be archived.".to_owned()),
        };
        let archive_id = self.alloc("AR");
        self.archive.insert(
            0,
            ArchivedRecord {
                id: archive_id,
                label,
                reason: reason.to_owned(),
                at: TODAY.to_owned(),
                body,
            },
        );
        self.audit("changed", &format!("archived {kind} {id}"));
        Ok(())
    }

    pub fn restore(&mut self, archive_id: &str) -> Result<(), String> {
        let pos = self
            .archive
            .iter()
            .position(|r| r.id == archive_id)
            .ok_or_else(|| "Archived record not found.".to_owned())?;
        let record = self.archive.remove(pos);
        match record.body {
            ArchiveBody::Lead(lead) => {
                if !self.leads.iter().any(|r| r.id == lead.id) {
                    self.leads.insert(0, lead);
                }
            }
            ArchiveBody::Client(client) => {
                if !self.clients.iter().any(|r| r.id == client.id) {
                    self.clients.insert(0, client);
                }
            }
            ArchiveBody::Proposal(proposal) => {
                if !self.proposals.iter().any(|r| r.id == proposal.id) {
                    self.proposals.insert(0, proposal);
                }
            }
            ArchiveBody::Contract(contract) => {
                if !self.contracts.iter().any(|r| r.id == contract.id) {
                    self.contracts.insert(0, contract);
                }
            }
            ArchiveBody::Invoice(invoice) => {
                if !self.invoices.iter().any(|r| r.id == invoice.id) {
                    self.invoices.insert(0, invoice);
                }
            }
        }
        self.audit("changed", &format!("restored {archive_id}"));
        Ok(())
    }

    pub fn send_message(&mut self, thread_id: &str, body: &str) -> Result<(), String> {
        let text = body.trim();
        if text.is_empty() {
            return Err("Write a message first.".to_owned());
        }
        let id = self.alloc("MSG");
        let thread = self
            .threads
            .iter_mut()
            .find(|t| t.id == thread_id)
            .ok_or_else(|| "Conversation not found.".to_owned())?;
        let channel = thread.channel.clone();
        thread.messages.push(ChatMessage {
            id,
            channel,
            body: text.to_owned(),
            from_client: false,
            at: format!("{TODAY} 14:45"),
        });
        self.audit("changed", &format!("message in {thread_id}"));
        Ok(())
    }

    pub fn ensure_thread(&mut self, client_id: &str, channel: &str) -> String {
        if let Some(thread) = self
            .threads
            .iter()
            .find(|t| t.client_id == client_id && t.channel == channel)
        {
            return thread.id.clone();
        }
        let id = self.alloc("CH");
        self.threads.insert(
            0,
            ChatThread {
                id: id.clone(),
                client_id: client_id.to_owned(),
                channel: channel.to_owned(),
                messages: Vec::new(),
            },
        );
        id
    }

    pub fn request_revision(&mut self, id: &str, note: &str) -> Result<(), String> {
        let note = note.trim();
        if note.is_empty() {
            return Err("Write a note first.".to_owned());
        }
        let comment_id = self.alloc("CM");
        let title = {
            let proposal = self
                .proposals
                .iter_mut()
                .find(|proposal| proposal.id == id)
                .ok_or_else(|| "Proposal not found.".to_owned())?;
            if proposal.client_id != PORTAL_CLIENT_ID {
                return Err("This proposal is not on your folio.".to_owned());
            }
            let version = proposal
                .versions
                .iter()
                .map(|row| row.version)
                .max()
                .unwrap_or(0)
                + 1;
            proposal.comments.insert(
                0,
                Comment {
                    id: comment_id,
                    author: "You".to_owned(),
                    body: note.to_owned(),
                    at: TODAY.to_owned(),
                },
            );
            proposal.versions.push(ProposalVersion {
                version,
                note: note.to_owned(),
                at: TODAY.to_owned(),
            });
            proposal.status = "revision".to_owned();
            proposal.title.clone()
        };
        self.audit("changed", &format!("revision requested on {id}"));
        self.notify_client(
            PORTAL_CLIENT_ID,
            "Revision requested",
            &format!("A note was added on {title}."),
        );
        Ok(())
    }

    pub fn client_decide(&mut self, id: &str, accept: bool, signature: &str) -> Result<(), String> {
        let signature = signature.trim();
        if signature.is_empty() {
            return Err("Type your name to sign.".to_owned());
        }
        let title = {
            let proposal = self
                .proposals
                .iter_mut()
                .find(|proposal| proposal.id == id)
                .ok_or_else(|| "Proposal not found.".to_owned())?;
            if proposal.client_id != PORTAL_CLIENT_ID {
                return Err("This proposal is not on your folio.".to_owned());
            }
            proposal.signature = signature.to_owned();
            if !accept {
                proposal.status = "rejected".to_owned();
                proposal.confirmed = false;
            }
            proposal.title.clone()
        };
        if accept {
            self.mark_proposal(id, "confirmed")?;
            self.audit("changed", &format!("client signed proposal {id}"));
            self.notify_client(
                PORTAL_CLIENT_ID,
                "Proposal accepted",
                &format!("{title} was signed and confirmed."),
            );
        } else {
            self.audit("changed", &format!("client rejected proposal {id}"));
            self.notify_client(
                PORTAL_CLIENT_ID,
                "Proposal rejected",
                &format!("{title} was rejected."),
            );
        }
        Ok(())
    }

    pub fn confirm_contract(&mut self, id: &str) -> Result<(), String> {
        let title = {
            let contract = self
                .contracts
                .iter_mut()
                .find(|contract| contract.id == id)
                .ok_or_else(|| "Contract not found.".to_owned())?;
            if contract.client_id != PORTAL_CLIENT_ID {
                return Err("This contract is not on your folio.".to_owned());
            }
            contract.confirmed = true;
            contract.title.clone()
        };
        self.audit("changed", &format!("client confirmed contract {id}"));
        self.notify_client(
            PORTAL_CLIENT_ID,
            "Contract confirmed",
            &format!("{title} was confirmed."),
        );
        Ok(())
    }

    pub fn upload_document(&mut self, name: &str, kind: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Enter a document name.".to_owned());
        }
        let kind = if kind.trim().is_empty() {
            "other"
        } else {
            kind.trim()
        };
        let id = self.alloc("DC");
        self.documents.insert(
            0,
            Document {
                id: id.clone(),
                client_id: PORTAL_CLIENT_ID.to_owned(),
                name: name.to_owned(),
                kind: kind.to_owned(),
                expires: String::new(),
                status: "uploaded".to_owned(),
                access: Vec::new(),
            },
        );
        self.audit("changed", &format!("uploaded document {id}"));
        self.notify_client(
            PORTAL_CLIENT_ID,
            "Document uploaded",
            &format!("{name} was added to your folio."),
        );
        Ok(id)
    }

    pub fn client_message(&mut self, body: &str) -> Result<(), String> {
        let text = body.trim();
        if text.is_empty() {
            return Err("Write a message first.".to_owned());
        }
        let thread_id = self.ensure_thread(PORTAL_CLIENT_ID, "portal");
        let id = self.alloc("MSG");
        let thread = self
            .threads
            .iter_mut()
            .find(|thread| thread.id == thread_id)
            .ok_or_else(|| "Conversation not found.".to_owned())?;
        thread.messages.push(ChatMessage {
            id,
            channel: "portal".to_owned(),
            body: text.to_owned(),
            from_client: true,
            at: format!("{TODAY} 14:45"),
        });
        self.audit("changed", &format!("client message in {thread_id}"));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(officer: &str, start: &str, end: &str) -> CalendarItem {
        CalendarItem {
            id: format!("{officer}-{start}"),
            title: "Booked".into(),
            date: "2026-12-16".into(),
            start: start.into(),
            end: end.into(),
            officer: officer.into(),
            client_id: String::new(),
            kind: "team".into(),
        }
    }

    #[test]
    fn an_empty_day_is_open() {
        assert!(!schedule_is_full(&[], "ST-0003", "2026-12-16"));
    }

    #[test]
    fn a_thirty_minute_gap_stays_open() {
        let items = vec![
            slot("ST-0003", "08:00", "12:00"),
            slot("ST-0003", "12:30", "17:00"),
        ];
        assert!(!schedule_is_full(&items, "ST-0003", "2026-12-16"));
    }

    #[test]
    fn a_covered_day_is_full() {
        let items = vec![
            slot("ST-0003", "08:00", "12:00"),
            slot("ST-0003", "12:20", "17:00"),
        ];
        assert!(schedule_is_full(&items, "ST-0003", "2026-12-16"));
    }

    #[test]
    fn another_officers_bookings_do_not_count() {
        let items = vec![slot("ST-0004", "08:00", "17:00")];
        assert!(!schedule_is_full(&items, "ST-0003", "2026-12-16"));
    }

    #[test]
    fn an_empty_officer_is_never_full() {
        let items = vec![slot("", "08:00", "17:00")];
        assert!(!schedule_is_full(&items, "", "2026-12-16"));
    }
}
