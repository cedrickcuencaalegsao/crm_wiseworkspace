# Wise CRM Rebuild: Features by User Type

> Feature inventory for the Wise CRM rebuild, organized by who uses it: **Client, Marketing, Sales, Documentation, Admin, Dev**. It merges parity with the existing PHP Wise CRM, the CEO's reference CRM (Mirailit "Education Agency CRM" demo), and decisions made on the project so far.

**Status:** Checked against the code at commit d1264d8. Of 99 features, 17 are implemented, 60 are partial and 22 are not implemented. See the Status column in each feature table.

**Legend**

- **Source:** `P` = parity with existing Wise CRM, `R` = CEO reference demo, `G` = gap versus popular CRMs, `D` = project decision
- **Priority:** `H` = release 1 (parity and core journey), `M` = soon after, `L` = later
- **Migrations:** database tables and columns the feature needs. `Done` = all exist, `Partial` = only some exist, `Missing` = none exist, `N/A` = the feature needs no database changes
- **Frontend:** the screens for the feature. `Done` = the UI implements it with real data, `Partial` = the UI exists but uses sample data or misses parts, `Missing` = no UI, `N/A` = no UI is needed
- **Backend:** the API endpoints and server logic for the feature. `Done` = implemented, `Partial` = only some parts, `Missing` = none, `N/A` = no backend is needed
- **Status:** overall state of the feature. `Implemented` = working end to end, `Partial` = some parts work, `Not implemented` = not built yet

## Contents

1. [User types at a glance](#1-user-types-at-a-glance)
2. [Client](#2-client)
3. [Marketing](#3-marketing)
4. [Sales](#4-sales) (includes Case Officers, Consultants, Sales Managers, Finance)
5. [Documentation](#5-documentation) (Documentation, Processing, Admission Officers)
6. [Admin](#6-admin)
7. [Dev](#7-dev)
8. [End-to-end journey](#8-end-to-end-journey)
9. [Open questions](#9-open-questions)

---

## 1. User types at a glance

| User type | Login | Sees | Home screen |
|---|---|---|---|
| **Client** (student/applicant) | Portal | Only their own file | Journey dashboard |
| **Marketing** | Staff side | Leads, events, sources | Marketing dashboard |
| **Sales** (Sales Manager, Case Officer/Consultant, Finance) | Staff side | Assigned leads and students; Finance sees confirmed proposals, payments, contracts, commissions | Sales dashboard, **My Day** (consultants), Finance dashboard |
| **Documentation** (Documentation, Processing, Admission Officers) | Staff side | Endorsed clients, documents, applications, visa files | Documentation dashboard |
| **Admin** (Owner, Manager) | Admin side | Whole agency, all branches | Main dashboard |
| **Dev** | Developer/ops access | System, deployments, logs, data tooling (no client data by default) | System performance dashboard |

Staff may belong to several departments and then see the combined menu and dashboards of each. Every staff user logs in with MFA, sees real-time notifications and has an activity log entry for each change (see Admin A.4 and Dev V.1).

---

## 2. Client

Mobile-friendly portal, separate login, multi-language.

| # | Feature | Source | Pri | Migrations | Frontend | Backend | Status |
|---|---|---|---|---|---|---|---|
| C.1 | Journey dashboard: current stage and clear "what to do next" | R | H | Done | Partial | Missing | Partial |
| C.2 | Notifications and updates | P, R | H | Done | Partial | Partial | Partial |
| C.3 | Upload documents with a tap; see rejection reason; re-upload | R | H | Partial | Partial | Missing | Partial |
| C.4 | Follow applications live (draft, offer, enrollment) | R | H | Partial | Missing | Missing | Not implemented |
| C.5 | Follow visa progress | R | H | Partial | Missing | Missing | Not implemented |
| C.6 | View payments, invoices and receipts | R | H | Done | Partial | Partial | Partial |
| C.7 | Proposal and contract lookup and confirmation | P | H | Done | Partial | Partial | Partial |
| C.8 | Profile with engagement, payment, document, proposal and contract history | P | H | Done | Partial | Missing | Partial |
| C.9 | Chat with consultant | R | M | Done | Partial | Missing | Partial |
| C.10 | Comment on proposals, request revisions; payment status in own currency | G | M | Done | Partial | Partial | Partial |
| C.11 | Pay online from anywhere in the world through Stripe | D | M | Done | Partial | Partial | Partial |
| C.12 | E-signature for contracts | G | M | Done | Partial | Missing | Partial |
| C.13 | Portal language selection, regional date and phone formats | G | M | Partial | Partial | Missing | Partial |

```mermaid
flowchart TD
  A[Invite or login on phone] --> B[Journey dashboard: stage and next action]
  B --> C{Next action}
  C -->|Documents| D[Upload with a tap]
  D --> E{Reviewed?}
  E -->|Rejected| F[See reason and re-upload]
  F --> D
  E -->|Approved| B
  C -->|Proposal or contract| G[View, comment, accept or sign]
  C -->|Payment| H[View invoice, pay, get receipt]
  C -->|Application or visa| I[Follow progress live]
  C -->|Question| J[Chat with consultant]
```

---

## 3. Marketing

| # | Feature | Source | Pri | Migrations | Frontend | Backend | Status |
|---|---|---|---|---|---|---|---|
| M.1 | Marketing dashboard and notifications; new leads by source | P, R | H | Done | Done | Done | Implemented |
| M.2 | Lead add, update, view; comments and notes | P | H | Done | Done | Done | Implemented |
| M.3 | Lead assignment to case officer schedules | P | H | Done | Done | Done | Implemented |
| M.4 | Lead reassignment with full history | P | H | Done | Done | Done | Implemented |
| M.5 | Event management and lead registration | P | H | Done | Done | Done | Implemented |
| M.6 | FSW leads management | P | H | Done | Done | Done | Implemented |
| M.7 | **Kanban leads pipeline:** source, study plans, next follow-up on each card; drag to move stage (drag and drop built in Rust, no JavaScript) | R, G, D | H | Done | Partial | Done | Partial |
| M.8 | Free counseling web form on the public website that creates leads | R, G | H | Done | Partial | Done | Partial |
| M.9 | Walk-in registration form laid out like the paper form; printable | R | H | Done | Partial | Done | Partial |
| M.10 | Duplicate detection; lead import/export | G | M | Done | Done | Done | Implemented |
| M.11 | Facebook lead forms | R | L | Partial | Missing | Missing | Not implemented |

```mermaid
flowchart TD
  A[Marketing dashboard] --> B{Lead source}
  B -->|Website form| C[Lead auto-created]
  B -->|Event| D[Register at event]
  B -->|Walk-in or referral| E[Add manually]
  C --> F[Kanban pipeline]
  D --> F
  E --> F
  F --> G[Assign to case officer]
  G --> H[Notes, reassign with history]
```

---

## 4. Sales

Covers Sales Managers, Case Officers/Consultants and Finance (Accounting). Finance is grouped here because it handles proposals, contracts and payments after sales endorsement; tell me if it should be its own section.

### 4.1 Sales Manager and Case Officer / Consultant

| # | Feature | Source | Pri | Migrations | Frontend | Backend | Status |
|---|---|---|---|---|---|---|---|
| S.1 | Sales dashboard and notifications; lead listings, assignments, engagements, Top-50 | P | H | Done | Partial | Done | Partial |
| S.2 | **My Day** (consultant home): tasks, follow-ups, documents to review, unread chats; own students only | R | H | Done | Missing | Missing | Not implemented |
| S.3 | Lead scheduling, appointments, conflict detection | P, G | H | Done | Partial | Done | Partial |
| S.4 | One-click **lead to client folio conversion**, keeping engagement and reassignment history | P, R | H | Done | Done | Done | Implemented |
| S.5 | Searchable client list; filter by status, destination, consultant, branch; bulk reassign; Excel export | R | H | Done | Partial | Partial | Partial |
| S.6 | Client file in tabs: personal, academics, English scores, budget; documents, applications, visa, payments, tasks, messages | R | H | Partial | Partial | Partial | Partial |
| S.7 | Applicant details: nationality, residence, language, time zone, destination and program | G | H | Done | Partial | Partial | Partial |
| S.8 | Per-client activity log | R | H | Done | Partial | Partial | Partial |
| S.9 | **Course finder:** match grades, English score, budget to eligible courses; one click starts an application | R | H | Partial | Missing | Missing | Not implemented |
| S.10 | **Institution hub** lookup: universities, courses, fees, intakes, commission rates, entry requirements | R | H | Partial | Partial | Partial | Partial |
| S.11 | **Applications board** (Kanban): draft, submitted, offer, enrollment; offer conditions and history | R | H | Partial | Missing | Missing | Not implemented |
| S.12 | Accepted offer automatically opens a visa file | R | H | Partial | Missing | Missing | Not implemented |
| S.13 | **Visa tracker:** CAS/COE, biometrics, lodgement, decision; per-country checklist; success rate | R | H | Missing | Missing | Missing | Not implemented |
| S.14 | Client proposals (study programs and other services) with portal confirmation | P | H | Done | Partial | Partial | Partial |
| S.15 | Contracts and proposal lookup; immutable versions | P, G | H | Done | Partial | Partial | Partial |
| S.16 | Endorsement to Accounting and Documentation | P | H | Done | Partial | Missing | Partial |
| S.17 | Tasks linked to leads, clients and proposals; overdue auto-flagged | R, G | H | Done | Partial | Missing | Partial |
| S.18 | Calendars, reminders, time zones | G | M | Done | Partial | Partial | Partial |
| S.19 | Messages and direct chat (WhatsApp first, Messenger, email, SMS) in one inbox | R, G | M | Done | Partial | Missing | Partial |
| S.20 | Proposal builder: templates, blocks, line items, discounts, taxes, milestones, PDF | G | M | Done | Partial | Partial | Partial |
| S.21 | Multi-level approvals conditional on price or discount | G | M | Done | Done | Done | Implemented |
| S.22 | Team and branches view: caseload and results | R | M | Done | Partial | Partial | Partial |
| S.23 | Family members/dependents on a folio (to confirm) | G | M | Done | Missing | Missing | Not implemented |

### 4.2 Finance (Accounting)

| # | Feature | Source | Pri | Migrations | Frontend | Backend | Status |
|---|---|---|---|---|---|---|---|
| S.F1 | Finance dashboard and notifications; client lookup | P | H | Done | Partial | Done | Partial |
| S.F2 | Payments management for confirmed proposals | P | H | Done | Done | Done | Implemented |
| S.F3 | Contracts management: initial consultation, MOA education services, MOA generic services, retainer | P | H | Done | Partial | Missing | Partial |
| S.F4 | Record payments by method (cash, bank transfer, local e-wallets) | R | H | Done | Partial | Done | Partial |
| S.F5 | **Instant receipts**, printable and shareable | R | H | Partial | Missing | Missing | Not implemented |
| S.F6 | Invoices, partial payments, refunds, payment reminders | R, G | H | Done | Done | Done | Implemented |
| S.F7 | **University commission tracking:** expected, invoiced, received | R | H | Missing | Missing | Missing | Not implemented |
| S.F8 | Stripe payments from clients abroad | D | M | Done | Partial | Partial | Partial |
| S.F9 | Multi-currency (PHP, USD, CAD, EUR, SGD) with integer minor units | G | M | Done | Done | Done | Implemented |
| S.F10 | Finance reports and export | G | M | Done | Partial | Partial | Partial |
| S.F11 | Accounting integration | R | L | Missing | Missing | Missing | Not implemented |

```mermaid
flowchart TD
  A[My Day] --> B[Open lead]
  B --> C[Contact, note, follow-up]
  C --> D{Ready?}
  D -->|Yes| E[Convert to client folio]
  E --> F[Profile and course finder]
  F --> G[Start application]
  G --> H[Proposal and contract]
  H --> I{Client confirms?}
  I -->|Revision| H
  I -->|Yes| J[Endorse to Finance and Documentation]
  J --> K[Finance: invoice, payment, receipt]
  J --> L[Documentation: documents]
  L --> M[Offer accepted, visa file opens]
  M --> N[Visa decision]
```

---

## 5. Documentation

Documentation, Processing and Admission Officers.

| # | Feature | Source | Pri | Migrations | Frontend | Backend | Status |
|---|---|---|---|---|---|---|---|
| D.1 | Documentation dashboard and notifications | P | H | Done | Done | Done | Implemented |
| D.2 | Client assignment to admission and processing officers | P | H | Done | Partial | Missing | Partial |
| D.3 | Client, proposal and contract lookups | P | H | Done | Partial | Partial | Partial |
| D.4 | Client notes; progress and stages | P | H | Done | Partial | Missing | Partial |
| D.5 | Client document management by document type | P | H | Done | Partial | Missing | Partial |
| D.6 | **Document checklist adapts to destination country** | R | H | Partial | Missing | Missing | Not implemented |
| D.7 | View files in browser; **approve in one click or reject with a reason** shown to the client at once | R | H | Partial | Partial | Missing | Partial |
| D.8 | **Document hub:** everything awaiting review across the agency | R | H | Done | Partial | Missing | Partial |
| D.9 | Application and visa checklist support | R | H | Partial | Missing | Missing | Not implemented |
| D.10 | Document and permit expiry reminders (passport, permit, test results) | G | M | Done | Partial | Missing | Partial |
| D.11 | Strict controls on passports and IDs: field-level access, access logging, expiring downloads | G | H | Partial | Partial | Missing | Not implemented |

```mermaid
flowchart TD
  A[Documentation dashboard] --> B[Client assigned]
  B --> C[Country checklist]
  C --> D[View uploaded file]
  D -->|Valid| E[Approve]
  D -->|Problem| F[Reject with reason]
  F --> G[Client re-uploads]
  G --> D
  E --> H{All approved?}
  H -->|Yes| I[Submit application or prepare visa file]
  H -->|No| C
  I --> J[Update stage and notes]
```

---

## 6. Admin

Owner, Manager and administrators. Full access.

| # | Feature | Source | Pri | Migrations | Frontend | Backend | Status |
|---|---|---|---|---|---|---|---|
| A.1 | **Main dashboard:** new leads, active applications, visas granted, money collected this month | R | H | Done | Done | Done | Implemented |
| A.2 | **Journey funnel** (inquiry to visa) showing drop-off | R | H | Done | Done | Done | Implemented |
| A.3 | Consultant leaderboard and rankings; alerts (unassigned students, documents waiting, overdue follow-ups) | R, D | H | Done | Done | Done | Implemented |
| A.4 | Users, roles and departments; per-branch permissions enforced on the server; staff in multiple departments | P, G | H | Done | Partial | Partial | Partial |
| A.5 | MFA policy; audit log viewer (who viewed, changed, downloaded, exported) | G | H | Done | Partial | Partial | Partial |
| A.6 | Management of leads, clients, proposals, payments, contracts, packages and services | P | H | Done | Partial | Partial | Partial |
| A.7 | Masterlists: document types, stages, programs, schools, lead sources, countries | P | H | Done | Partial | Missing | Partial |
| A.8 | **Institution management:** universities, courses, fees, intakes, commission rates, entry requirements | R | H | Partial | Missing | Partial | Partial |
| A.9 | Settings: document checklists per country, application stages, visa checklists, fees, branding | R | H | Partial | Partial | Missing | Not implemented |
| A.10 | Complete dashboards for each department | D | H | Done | Done | Done | Implemented |
| A.11 | Export dashboards to spreadsheet, Excel or PDF | D | H | N/A | Missing | Missing | Not implemented |
| A.12 | Reports: lead sources, conversions, revenue, commission, proposal performance | R, G | M | Done | Partial | Partial | Partial |
| A.13 | Team and branches: caseload and results across branches | R | M | Partial | Partial | Partial | Partial |
| A.14 | Bulk reassign and Excel export of clients | R | H | Done | Missing | Missing | Not implemented |
| A.15 | Archive recovery (restore soft-deleted data) | D | H | Done | Partial | Partial | Partial |
| A.16 | Branches and countries on every record | P | H | Partial | Partial | Partial | Partial |

```mermaid
flowchart TD
  A[Main dashboard] --> B{Needs attention}
  B -->|Unassigned| C[Assign or bulk reassign]
  B -->|Documents waiting| D[Document hub]
  B -->|Results| E[Reports and branches]
  B -->|Setup| F[Settings and masterlists]
  B -->|Access| G[Users, roles, audit log]
  E --> H[Export PDF or Excel]
  B --> I[Restore from archive]
```

---

## 7. Dev

Engineering and operations. These are system features, not client-facing.

| # | Feature | Source | Pri | Migrations | Frontend | Backend | Status |
|---|---|---|---|---|---|---|---|
| V.1 | **System performance dashboard:** requests per second, queued and pending requests, error rate, success rate | D | H | Done | Partial | Partial | Partial |
| V.2 | **Automatic database backup every 3 hours** with a tested restore | D | H | N/A | Partial | Missing | Not implemented |
| V.3 | **Soft delete to an archive database** instead of permanent deletion | D | H | Done | Partial | Partial | Partial |
| V.4 | Error reporting: every error emailed to the team in detail, plus SMS alert | D | H | Done | Partial | Partial | Partial |
| V.5 | Speed: indexed tables, 50-row paging, no full-table loads | D | H | Done | Partial | Partial | Partial |
| V.6 | Dashboards through **GraphQL**; PDF report export through **gRPC**; REST elsewhere | D | H | N/A | Done | Partial | Partial |
| V.7 | Upload pipeline: compress image, encrypt, store on company server, update database, notify uploader | D | H | Partial | Partial | Missing | Not implemented |
| V.8 | Files stored on company server (S3-compatible optional); Rust image compressor (candidate crate `imgc`) | D | H | Partial | Missing | Missing | Not implemented |
| V.9 | Structured logs with request IDs, health endpoints, metrics and alerts | G | H | Partial | Partial | Partial | Partial |
| V.10 | Data migration from old Wise CRM: mapping, import scripts, reconciliation, parallel run, rollback | P | H | Missing | Missing | Missing | Not implemented |
| V.11 | CI/CD with automated tests and migrations | G | H | N/A | N/A | Partial | Partial |
| V.12 | Fix known old-system defects (slow pages, inconsistent 404 then 500 errors) | D | H | N/A | Partial | Partial | Partial |
| V.13 | Public REST API, import/export tooling | G | L | Done | Partial | Partial | Partial |
| V.14 | Job queue and worker for emails, messages, reminders, PDFs | G | M | Done | Missing | Partial | Partial |

**Technology decisions so far**

| Area | Decision |
|---|---|
| Frontend | Dioxus (replaces Next.js); drag and drop built from scratch in Rust if missing |
| Backend | Axum (Rust), Domain-Driven Design |
| Database | PostgreSQL |
| APIs | REST general, GraphQL dashboards, gRPC PDF export |
| Storage | Company server (S3-compatible optional) |
| Payments | Stripe |

```mermaid
flowchart LR
  A[Upload] --> B[Compress image]
  B --> C[Encrypt]
  C --> D[Store on company server]
  D --> E[Update database]
  E --> F[Notify uploader]
  G[Delete request] --> H[Move to archive database]
  H --> I[Restorable by Admin]
  J[Error] --> K[Email team and SMS]
```

---

## 8. End-to-end journey

```mermaid
sequenceDiagram
  participant M as Marketing
  participant S as Sales
  participant C as Client Portal
  participant F as Finance
  participant D as Documentation
  M->>S: Lead captured and assigned
  S->>S: Convert lead to client folio
  S->>C: Send proposal and contract
  C-->>S: Client confirms
  S->>F: Endorse for payment
  S->>D: Endorse for documents
  F->>C: Invoice and receipt
  C->>D: Uploads documents
  D-->>C: Approve or reject with reason
  D->>S: Documents complete, application submitted
  S->>S: Offer accepted, visa file opens
  S->>C: Visa progress and decision
```

---

## 9. Open questions

- Does the new CRM replace the existing Wise CRM scope entirely, or only add the reference demo's modules? (Contracts, MOA and endorsement handoffs are not in the demo.)
- Should Finance be its own section, or stay under Sales?
- Are study programs the main business, or do work and residency immigration cases matter equally?
- Which local payment methods should be supported (for example GCash, Maya, bank transfer)?
- Which optional extras are wanted now: WhatsApp/SMS alerts, Facebook lead forms, accounting?
- Can one client folio include family members or dependents?
- Which e-signature standards must contracts meet for the countries involved?