use super::model::*;

const COUNT: usize = 62;

const FIRST: &[&str] = &[
    "Ana", "Luis", "Maya", "Noah", "Mia", "Leo", "Ava", "Owen", "Luna", "Kai", "Ivy", "Evan",
    "Nora", "Jude", "Ruby", "Seth", "Cora", "Theo", "Willa", "Nico",
];
const LAST: &[&str] = &[
    "Reyes", "Santos", "Cruz", "Garcia", "Tan", "Lim", "Flores", "Ramos", "Diaz", "Navarro",
    "Torres", "Aquino", "Bautista", "Castro", "Delos",
];
const SOURCES: &[&str] = &[
    "Facebook", "Website", "Walk-in", "Referral", "Event", "Web form",
];
const INTERESTS: &[&str] = &[
    "Student Visa",
    "Tourist Visa",
    "Work Permit",
    "Study Program",
    "Permanent Residence",
];
const BRANCHES: &[&str] = &["Manila", "Cebu", "Davao"];

fn pick<'a>(items: &'a [&'a str], i: usize) -> &'a str {
    items[i % items.len()]
}

fn date_for(i: usize) -> String {
    let day = (i % 27) + 1;
    let month = (i % 12) + 1;
    format!("2026-{month:02}-{day:02}")
}

fn person(i: usize) -> (String, String) {
    (pick(FIRST, i).to_owned(), pick(LAST, i + 3).to_owned())
}

fn fill_master(list: &str, real: &[&str], out: &mut Vec<MasterItem>) {
    for i in 0..55 {
        let name = if i < real.len() {
            real[i].to_owned()
        } else {
            format!("{list} {i:02}")
        };
        out.push(MasterItem {
            id: format!("MS-{list}-{i:02}"),
            list: list.to_owned(),
            name,
            code: format!("{list}-{i:02}"),
        });
    }
}

pub fn seed() -> Workspace {
    let mut staff = vec![
        StaffUser {
            id: "ST-0001".into(),
            name: "Maya Cruz".into(),
            email: "maya@wise.example".into(),
            roles: vec!["marketing_officer".into()],
            departments: vec!["marketing".into()],
            branch: "Manila".into(),
        },
        StaffUser {
            id: "ST-0002".into(),
            name: "Luis Tan".into(),
            email: "luis@wise.example".into(),
            roles: vec!["sales_manager".into()],
            departments: vec!["sales".into()],
            branch: "Manila".into(),
        },
        StaffUser {
            id: "ST-0003".into(),
            name: "Ava Santos".into(),
            email: "ava@wise.example".into(),
            roles: vec!["case_officer".into()],
            departments: vec!["sales".into()],
            branch: "Manila".into(),
        },
        StaffUser {
            id: "ST-0004".into(),
            name: "Noah Reyes".into(),
            email: "noah@wise.example".into(),
            roles: vec!["case_officer".into()],
            departments: vec!["sales".into()],
            branch: "Cebu".into(),
        },
        StaffUser {
            id: "ST-0005".into(),
            name: "Mia Garcia".into(),
            email: "mia@wise.example".into(),
            roles: vec!["accountant".into()],
            departments: vec!["accounting".into()],
            branch: "Manila".into(),
        },
        StaffUser {
            id: "ST-0006".into(),
            name: "Leo Flores".into(),
            email: "leo@wise.example".into(),
            roles: vec!["documentation_officer".into()],
            departments: vec!["documentation".into()],
            branch: "Manila".into(),
        },
        StaffUser {
            id: "ST-0007".into(),
            name: "Ivy Ramos".into(),
            email: "ivy@wise.example".into(),
            roles: vec!["documentation_officer".into()],
            departments: vec!["documentation".into()],
            branch: "Davao".into(),
        },
        StaffUser {
            id: "ST-0008".into(),
            name: "Owen Diaz".into(),
            email: "owen@wise.example".into(),
            roles: vec!["sales_manager".into(), "documentation_officer".into()],
            departments: vec!["sales".into(), "documentation".into()],
            branch: "Cebu".into(),
        },
        StaffUser {
            id: "ST-0009".into(),
            name: "Cora Lim".into(),
            email: "cora@wise.example".into(),
            roles: vec!["admin".into()],
            departments: vec![
                "marketing".into(),
                "sales".into(),
                "accounting".into(),
                "documentation".into(),
            ],
            branch: "Manila".into(),
        },
    ];
    let role_cycle = [
        ("case_officer", "sales"),
        ("marketing_officer", "marketing"),
        ("accountant", "accounting"),
        ("documentation_officer", "documentation"),
    ];
    for i in staff.len()..55 {
        let (first, last) = person(i);
        let (role, dept) = role_cycle[i % role_cycle.len()];
        staff.push(StaffUser {
            id: format!("ST-{i:04}"),
            name: format!("{first} {last}"),
            email: format!("{}.{}@wise.example", first.to_ascii_lowercase(), i),
            roles: vec![role.into()],
            departments: vec![dept.into()],
            branch: pick(BRANCHES, i).to_owned(),
        });
    }
    let officers: Vec<String> = staff
        .iter()
        .filter(|s| s.roles.iter().any(|r| r == "case_officer"))
        .map(|s| s.id.clone())
        .collect();
    let doc_officers: Vec<String> = staff
        .iter()
        .filter(|s| s.roles.iter().any(|r| r == "documentation_officer"))
        .map(|s| s.id.clone())
        .collect();

    let mut leads = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        let (first, last) = person(i);
        let converted = i % 11 == 0;
        let stage = if converted {
            "Converted"
        } else {
            LEAD_STAGES[i % 4]
        };
        let officer = officers[i % officers.len()].clone();
        leads.push(Lead {
            id: format!("LD-{i:04}"),
            first_name: first.clone(),
            last_name: last.clone(),
            email: format!("{}.{}@mail.example", first.to_ascii_lowercase(), i),
            phone: format!("+63917{:07}", 1_000_000 + i),
            source: pick(SOURCES, i).to_owned(),
            interest: pick(INTERESTS, i).to_owned(),
            stage: stage.to_owned(),
            fsw: i % 5 == 0,
            form_id: if i % 6 == 0 {
                Some(format!("FM-{:04}", i % 55))
            } else {
                None
            },
            assigned_to: officer.clone(),
            schedule: pick(SCHEDULES, i).to_owned(),
            score: 100 - (i % 40) as u32,
            client_id: if converted {
                Some(format!("CL-{i:04}"))
            } else {
                None
            },
            comments: vec![Comment {
                id: format!("CM-{i:04}"),
                author: "Maya Cruz".into(),
                body: "Asked about timelines and fees.".into(),
                at: date_for(i),
            }],
            history: if i % 9 == 0 {
                vec![Reassignment {
                    id: format!("RH-{i:04}"),
                    from_officer: officers[(i + 1) % officers.len()].clone(),
                    to_officer: officer,
                    reason: "Schedule change.".into(),
                    at: date_for(i),
                }]
            } else {
                Vec::new()
            },
            engagements: vec![Engagement {
                id: format!("EG-{i:04}"),
                kind: if i % 2 == 0 { "call" } else { "meeting" }.into(),
                note: "First conversation.".into(),
                at: date_for(i),
                by: "Ava Santos".into(),
            }],
            created_on: date_for(i),
        });
    }

    let mut clients = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        let (first, last) = person(i + 2);
        clients.push(Client {
            id: format!("CL-{i:04}"),
            lead_id: if i % 11 == 0 {
                Some(format!("LD-{i:04}"))
            } else {
                None
            },
            name: format!("{first} {last}"),
            email: format!("client.{i}@mail.example"),
            phone: format!("+63918{:07}", 2_000_000 + i),
            stage: CLIENT_STAGES[i % CLIENT_STAGES.len()].to_owned(),
            admission_officer: doc_officers[i % doc_officers.len()].clone(),
            processing_officer: doc_officers[(i + 1) % doc_officers.len()].clone(),
            case_officer: officers[i % officers.len()].clone(),
            endorsed_finance: i % 4 == 0,
            endorsed_documentation: i % 4 == 0,
            notes: vec![Comment {
                id: format!("CN-{i:04}"),
                author: "Leo Flores".into(),
                body: "Waiting on passport bio page.".into(),
                at: date_for(i),
            }],
            engagements: vec![Engagement {
                id: format!("CE-{i:04}"),
                kind: "meeting".into(),
                note: "Reviewed the service plan.".into(),
                at: date_for(i),
                by: "Luis Tan".into(),
            }],
        });
    }

    let mut proposals = Vec::with_capacity(COUNT);
    let early = [
        "draft", "pending", "approved", "sent", "viewed", "rejected", "pending", "draft",
    ];
    for i in 0..COUNT {
        let price = (50_000 + (i % 20) * 10_000) * 100;
        let discount = (i % 20) as u32;
        let status = if i < early.len() {
            early[i]
        } else {
            "confirmed"
        };
        let mut proposal = Proposal {
            id: format!("PR-{i:04}"),
            client_id: format!("CL-{i:04}"),
            title: format!("{} proposal", pick(INTERESTS, i)),
            template: pick(PROPOSAL_TEMPLATES, i).to_owned(),
            status: status.to_owned(),
            currency: pick(CURRENCIES, i).to_owned(),
            price: price as i64,
            discount_pct: discount,
            items: vec![ProposalItem {
                name: "Professional fees".into(),
                amount: price as i64,
            }],
            versions: vec![ProposalVersion {
                version: 1,
                note: "Initial version.".into(),
                at: date_for(i),
            }],
            comments: if i == 8 {
                vec![Comment {
                    id: "CM-PORTAL".into(),
                    author: "You".into(),
                    body: "Please clarify the school list.".into(),
                    at: date_for(i),
                }]
            } else {
                Vec::new()
            },
            signature: String::new(),
            approvals_needed: 1,
            approvals_done: if status == "confirmed"
                || status == "approved"
                || status == "sent"
                || status == "viewed"
            {
                2
            } else if status == "pending" {
                1
            } else {
                0
            },
            confirmed: status == "confirmed",
        };
        proposal.sync_policy();
        if proposal.approvals_done > proposal.approvals_needed {
            proposal.approvals_done = proposal.approvals_needed;
        }
        proposals.push(proposal);
    }

    let kinds = [
        "initial_consultation",
        "moa_education",
        "moa_generic",
        "retainer",
    ];
    let mut contracts = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        let soon = i % 4 == 0;
        contracts.push(Contract {
            id: format!("CT-{i:04}"),
            client_id: format!("CL-{i:04}"),
            proposal_id: format!("PR-{i:04}"),
            kind: kinds[i % kinds.len()].to_owned(),
            title: format!("{} contract", contract_label(kinds[i % kinds.len()])),
            status: if soon { "expiring" } else { "active" }.into(),
            currency: pick(CURRENCIES, i).to_owned(),
            amount: proposals[i].price,
            starts: "2026-01-15".into(),
            expires: if soon { "2026-12-20" } else { "2027-06-01" }.into(),
            renewal_alert: soon,
            confirmed: false,
        });
    }

    let mut invoices = Vec::new();
    let mut payments = Vec::new();
    for (i, proposal) in proposals.iter().enumerate() {
        if !proposal.confirmed {
            continue;
        }
        let paid = if i % 5 == 0 {
            proposal.price / 2
        } else if i % 7 == 0 {
            proposal.price
        } else {
            0
        };
        let status = if paid <= 0 {
            "open"
        } else if paid >= proposal.price {
            "paid"
        } else {
            "partial"
        };
        let invoice_id = format!("IN-{i:04}");
        invoices.push(Invoice {
            id: invoice_id.clone(),
            client_id: proposal.client_id.clone(),
            proposal_id: proposal.id.clone(),
            currency: proposal.currency.clone(),
            total: proposal.price,
            paid,
            status: status.into(),
            reminder: if i % 6 == 0 {
                "Reminder sent 2026-12-01".into()
            } else {
                String::new()
            },
            stripe: "none".into(),
        });
        if paid > 0 {
            payments.push(Payment {
                id: format!("PM-{i:04}"),
                invoice_id,
                client_id: proposal.client_id.clone(),
                currency: proposal.currency.clone(),
                amount: paid,
                kind: "payment".into(),
                at: date_for(i),
                note: "Recorded against the confirmed proposal.".into(),
            });
        }
    }
    // Keep a second page of payment rows even when many invoices are still open.
    if payments.len() < 55 {
        let confirmed: Vec<&Proposal> = proposals.iter().filter(|p| p.confirmed).collect();
        let mut n = payments.len();
        while n < 55 && !confirmed.is_empty() {
            let proposal = confirmed[n % confirmed.len()];
            payments.push(Payment {
                id: format!("PM-X{n:04}"),
                invoice_id: format!(
                    "IN-{:04}",
                    proposal
                        .id
                        .trim_start_matches("PR-")
                        .parse::<usize>()
                        .unwrap_or(0)
                ),
                client_id: proposal.client_id.clone(),
                currency: proposal.currency.clone(),
                amount: 25_000,
                kind: "payment".into(),
                at: date_for(n),
                note: "Earlier installment.".into(),
            });
            n += 1;
        }
    }

    let doc_kinds = ["passport", "permit", "test", "other"];
    let mut documents = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        let expires = if i % 3 == 0 {
            "2026-11-01"
        } else if i % 3 == 1 {
            "2027-01-15"
        } else {
            "2028-01-01"
        };
        documents.push(Document {
            id: format!("DC-{i:04}"),
            client_id: format!("CL-{i:04}"),
            name: format!("{}-{:04}.pdf", doc_kinds[i % doc_kinds.len()], i),
            kind: doc_kinds[i % doc_kinds.len()].to_owned(),
            expires: expires.into(),
            status: if i % 8 == 0 {
                "compressing"
            } else if i % 8 == 1 {
                "encrypting"
            } else {
                "stored"
            }
            .into(),
            access: if i % 8 > 1 {
                vec![AccessLog {
                    at: date_for(i),
                    by: "Leo Flores".into(),
                    action: "viewed".into(),
                }]
            } else {
                Vec::new()
            },
        });
    }
    documents.push(Document {
        id: "DC-PORTAL".into(),
        client_id: PORTAL_CLIENT_ID.into(),
        name: "passport-bio.pdf".into(),
        kind: "passport".into(),
        expires: "2026-12-20".into(),
        status: "stored".into(),
        access: Vec::new(),
    });

    let mut tasks = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        let kind = if i % 3 == 0 {
            "follow_up"
        } else if i % 3 == 1 {
            "deadline"
        } else {
            "general"
        };
        let link_kind = if i % 3 == 0 {
            "proposal"
        } else if i % 3 == 1 {
            "client"
        } else {
            "lead"
        };
        let link_id = match link_kind {
            "proposal" => format!("PR-{i:04}"),
            "client" => format!("CL-{i:04}"),
            _ => format!("LD-{i:04}"),
        };
        tasks.push(Task {
            id: format!("TK-{i:04}"),
            title: match kind {
                "follow_up" => format!("Follow up after proposal sent: PR-{i:04}"),
                "deadline" => format!("Application deadline for CL-{i:04}"),
                _ => format!("Call back LD-{i:04}"),
            },
            due: date_for(i + 3),
            done: i % 6 == 0,
            scope: if i % 2 == 0 { "personal" } else { "team" }.into(),
            link_kind: link_kind.into(),
            link_id,
            owner: officers[i % officers.len()].clone(),
            kind: kind.into(),
        });
    }

    let mut calendar = vec![CalendarItem {
        id: "CA-DEMO".into(),
        title: "Consultation with Ava Santos".into(),
        date: "2026-12-16".into(),
        start: "09:00".into(),
        end: "10:00".into(),
        officer: "ST-0003".into(),
        client_id: "CL-0001".into(),
        kind: "team".into(),
    }];
    for i in 0..COUNT {
        let start_h = 8 + (i % 8);
        calendar.push(CalendarItem {
            id: format!("CA-{i:04}"),
            title: format!("Follow-up {}", i + 1),
            date: date_for(i),
            start: format!("{start_h:02}:00"),
            end: format!("{:02}:00", start_h + 1),
            officer: if i % 2 == 0 {
                officers[i % officers.len()].clone()
            } else {
                String::new()
            },
            client_id: format!("CL-{i:04}"),
            kind: if i % 2 == 0 { "team" } else { "personal" }.into(),
        });
    }
    calendar.push(CalendarItem {
        id: "CA-PORTAL".into(),
        title: "Officer call".into(),
        date: "2026-12-18".into(),
        start: "15:00".into(),
        end: "15:30".into(),
        officer: officers[8 % officers.len()].clone(),
        client_id: PORTAL_CLIENT_ID.into(),
        kind: "team".into(),
    });

    let mut notifications = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        notifications.push(Notification {
            id: format!("NT-{i:04}"),
            title: if i % 2 == 0 {
                "Proposal update"
            } else {
                "Document reminder"
            }
            .into(),
            body: if i % 10 == 8 {
                "Your folio has an update.".into()
            } else {
                format!("Sample notice {i} for your department.")
            },
            read: i % 4 == 0,
            at: date_for(i),
            client_id: if i % 10 == 8 {
                Some(PORTAL_CLIENT_ID.into())
            } else {
                None
            },
        });
    }

    let mut threads = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        let channel = pick(CHANNELS, i);
        threads.push(ChatThread {
            id: format!("CH-{i:04}"),
            client_id: format!("CL-{i:04}"),
            channel: channel.into(),
            messages: vec![ChatMessage {
                id: format!("MSG-{i:04}"),
                channel: channel.into(),
                body: "Can we review the next step?".into(),
                from_client: true,
                at: format!("{} 09:15", date_for(i)),
            }],
        });
    }

    let mut events = Vec::with_capacity(55);
    for i in 0..55 {
        events.push(MarketingEvent {
            id: format!("EV-{i:04}"),
            name: format!("Open house {}", i + 1),
            when: date_for(i),
            place: pick(BRANCHES, i).to_owned(),
            registrations: vec![format!("LD-{:04}", i % COUNT)],
        });
    }

    let mut forms = Vec::with_capacity(12);
    for i in 0..12 {
        forms.push(WebForm {
            id: format!("FM-{i:04}"),
            name: format!("{} inquiry", pick(INTERESTS, i)),
            source: pick(SOURCES, i).to_owned(),
            captures: (i * 3) as u32,
        });
    }

    let mut master = Vec::new();
    fill_master(
        "document_types",
        &["Passport", "Birth certificate", "Transcript", "IELTS"],
        &mut master,
    );
    fill_master(
        "stages",
        &["New", "Contacted", "Qualified", "Intake", "Visa"],
        &mut master,
    );
    fill_master(
        "programs",
        &[
            "Business",
            "Nursing",
            "Information technology",
            "Hospitality",
        ],
        &mut master,
    );
    fill_master(
        "schools",
        &["Wise Partner College", "North Campus", "Harbour Institute"],
        &mut master,
    );
    fill_master(
        "lead_sources",
        &["Facebook", "Website", "Walk-in", "Referral", "Event"],
        &mut master,
    );
    fill_master(
        "countries",
        &["Philippines", "Canada", "Australia", "Singapore", "Germany"],
        &mut master,
    );

    let mut catalog = Vec::with_capacity(55);
    for i in 0..55 {
        let kind = if i % 2 == 0 { "package" } else { "service" };
        catalog.push(PackageService {
            id: format!("PK-{i:04}"),
            kind: kind.into(),
            name: format!("{kind} {}", i + 1),
            price: (15_000 + i as i64 * 500) * 100,
            currency: pick(CURRENCIES, i).to_owned(),
        });
    }

    let mut schools = Vec::with_capacity(55);
    for i in 0..55 {
        schools.push(SchoolProgram {
            id: format!("SP-{i:04}"),
            school: format!("Partner school {}", (i % 12) + 1),
            program: pick(&["Business", "Nursing", "IT", "Hospitality"], i).to_owned(),
            country: pick(&["Canada", "Australia", "Germany", "Singapore"], i).to_owned(),
        });
    }

    let workflows = vec![
        WorkflowRule {
            id: "WF-0001".into(),
            name: "Proposal sent follow-up".into(),
            condition: "Proposal status becomes sent".into(),
            action: "Create a team follow-up task".into(),
            enabled: true,
        },
        WorkflowRule {
            id: "WF-0002".into(),
            name: "Document expiry".into(),
            condition: "Passport expires within 90 days".into(),
            action: "Notify Documentation".into(),
            enabled: true,
        },
        WorkflowRule {
            id: "WF-0003".into(),
            name: "High discount approval".into(),
            condition: "Discount is 15% or more".into(),
            action: "Require a second sales-manager approval".into(),
            enabled: false,
        },
    ];

    let api_keys = vec![ApiKey {
        id: "AK-0001".into(),
        name: "Reporting import".into(),
        token: "wise_live_sample_9f3a".into(),
        created: "2026-11-02".into(),
    }];

    let errors = vec![
        ErrorReport {
            id: "ER-0001".into(),
            title: "Payment webhook timeout".into(),
            detail: "Email report: request id req-1044, endpoint POST /api/payments, count 3. Stack: timeout waiting for the provider."
                .into(),
            sms: "SMS: payment webhook timeout, 3 times.".into(),
            at: "2026-12-13".into(),
            count: 3,
        },
        ErrorReport {
            id: "ER-0002".into(),
            title: "Export job failed".into(),
            detail: "Email report: request id req-1102, endpoint POST /api/exports, count 1. The file could not be stored."
                .into(),
            sms: "SMS: export job failed.".into(),
            at: "2026-12-12".into(),
            count: 1,
        },
    ];

    let backups = vec![
        BackupRun {
            id: "BK-0001".into(),
            at: "2026-12-14 12:00".into(),
            status: "verified".into(),
        },
        BackupRun {
            id: "BK-0002".into(),
            at: "2026-12-14 09:00".into(),
            status: "verified".into(),
        },
        BackupRun {
            id: "BK-0003".into(),
            at: "2026-12-14 06:00".into(),
            status: "verified".into(),
        },
    ];

    let archive = vec![ArchivedRecord {
        id: "AR-0001".into(),
        label: "Old inquiry".into(),
        reason: "Duplicate walk-in.".into(),
        at: "2026-11-20".into(),
        body: ArchiveBody::Lead(Lead {
            id: "LD-ARCH".into(),
            first_name: "Old".into(),
            last_name: "Inquiry".into(),
            email: "old.inquiry@mail.example".into(),
            phone: "+639170000000".into(),
            source: "Walk-in".into(),
            interest: "Tourist Visa".into(),
            stage: "Lost".into(),
            fsw: false,
            form_id: None,
            assigned_to: "ST-0003".into(),
            schedule: "Mon 09:00".into(),
            score: 5,
            client_id: None,
            comments: Vec::new(),
            history: Vec::new(),
            engagements: Vec::new(),
            created_on: "2026-10-02".into(),
        }),
    }];

    Workspace {
        leads,
        events,
        forms,
        clients,
        proposals,
        contracts,
        invoices,
        payments,
        documents,
        tasks,
        calendar,
        absences: Vec::new(),
        notifications,
        threads,
        staff,
        master,
        catalog,
        schools,
        audit: vec![AuditEntry {
            id: "AU-0001".into(),
            at: TODAY.into(),
            actor: "System".into(),
            action: "viewed".into(),
            target: "sample workspace".into(),
        }],
        archive,
        workflows,
        api_keys,
        errors,
        backups,
        mfa_enrolled: false,
        seq: 20_000,
    }
}
