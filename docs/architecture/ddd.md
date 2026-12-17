# Wise CRM backend: DDD refactor guide

Instructions for an AI coding agent (Cursor). Scope is `backend/` only. The Dioxus frontend does not use DDD.

> Sources: the backend code, the README and recorded project decisions. **Not yet checked against the Figma boards.** Where the README disagrees with this file (Next.js, S3-only storage), this file wins.

## 0. Rules for the agent

1. Do **one phase per session** (section 8). Stop and report when it is done.
2. A refactor changes structure, not behaviour. Keep routes, JSON field names, status codes, error codes and messages identical.
3. **Never edit an existing file in `database/migrations/`.** SQLx checks their checksums. Add a new numbered file instead.
4. Fix the issues in section 7 in **separate commits**, never inside a move.
5. After every phase run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
6. Do not add a crate, trait or abstraction that has no user yet.
7. If code and this file conflict, stop and ask.

## 1. Fixed decisions

| Area | Decision |
|---|---|
| HTTP | Axum |
| Database | PostgreSQL with SQLx |
| Cache and live fan-out | Redis, never the only copy of data |
| Dashboards | GraphQL, one complete dashboard per department under the main one |
| PDF report export | gRPC (spreadsheet and Excel export are also required) |
| Lists | Indexed, keyset paging, 50 rows per page |
| Files | Company server is the main store; S3-compatible storage is optional |
| Upload order | compress, encrypt, store, update database, notify uploader |
| Image compression | Rust crate, proposed name `imgc` |
| Direct payments | Stripe |
| Deletes | Moved to an archive so they can be recovered |
| Backups | Automatic, every 3 hours |
| Errors | Detailed email report and SMS alert |
| Access | Separate client, admin and staff access; staff can belong to several departments |

## 2. Current state

- `crates/auth` already has `domain / application / infrastructure`. **Use it as the reference pattern.**
- `crates/leads` and `crates/proposals` are empty files.
- `crates/shared_kernel` has `StaffId`, `Clock` and `Error`. `money`, `page`, `event`, `actor` are empty.
- `crates/api` holds SQL, rules, authorization and HTTP together: `rest/leads.rs`, `rest/calendar.rs`, `rest/audit.rs`, `graphql/mod.rs`, `websocket/websocket.rs`, `lead_scope.rs`.
- `bearer`, the UUID check, `client_ip` and date parsing are each copied in more than one place.
- `main_worker.rs` and `wiring.rs` are empty.

## 3. Bounded contexts

| Crate | Owns (tables) | Aggregate roots |
|---|---|---|
| `identity` (rename of `auth`) | branches, departments, roles, permissions, role_permissions, staff_*, portal_users, portal_sessions | StaffAccount, PortalAccount, Role |
| `catalog` | countries, document_types, stages, schools, programs, partner_institutions, lead_sources, services, packages, exchange_rates | one per masterlist, plain CRUD |
| `leads` | leads, lead_*, events | Lead, Event |
| `clients` | clients, client_* except client_documents | ClientFolio, Endorsement |
| `documents` | client_documents | Document |
| `proposals` | proposal_* and proposals | Proposal, ProposalTemplate |
| `contracts` | contracts, contract_signatures | Contract |
| `finance` | invoices, invoice_items, payments, refunds, stripe_webhook_events | Invoice, Payment |
| `messaging` | channel_consents, conversations, messages, message_templates | Conversation |
| `scheduling` | calendar_events, tasks, staff_absences | CalendarEvent, Task, Absence |
| `notifications` | notifications | Notification |
| `platform` | jobs, audit_logs, error_reports, system_metrics, archive_records | technical services, no rich domain |
| `reporting` | owns nothing | read models only |

Create a crate **only when a phase needs it**. `catalog` and `platform` are simple, so do not force aggregates on them.

### Relationships

```mermaid
flowchart LR
  identity --> leads
  leads -->|LeadConverted| clients
  clients --> proposals
  proposals -->|ProposalAccepted| contracts
  proposals -->|ProposalAccepted| finance
  proposals -->|ProposalAccepted| clients
  clients --> documents
  leads -->|LeadAssigned| scheduling
  leads -->|LeadStageChanged| notifications
```

Contexts refer to each other by ID. A domain crate never imports another context's domain.

## 4. Layout and dependency rules

```
backend/
  Cargo.toml            # [workspace] plus the root package
  crates/
    shared_kernel/
    <context>/src/
      lib.rs            # public facade only
      domain/           # entities, value objects, policies, repository traits
      application/      # commands, queries, handlers, ports, DTOs
      infrastructure/   # sqlx, redis, mappers, external providers
    api/src/
      rest/ graphql/ websocket/ sse/ middleware/ extract/
    app/                # main_api, main_worker, main_migrate, wiring, config
  database/
```

| Layer | May use | Must not use |
|---|---|---|
| domain | `std`, `shared_kernel` | sqlx, axum, serde, redis, tokio, the system clock |
| application | own domain, `shared_kernel`, serde for DTOs | sqlx, axum, redis |
| infrastructure | own domain and application, external crates | axum |
| api | application facades | SQL, business rules |
| app | everything | business rules |

Add `[workspace]` with an explicit `members` list. Do not use `crates/*` while some manifests are empty, or the build fails.

### Shared kernel

Keep it small:

- IDs: `StaffId`, `BranchId`, `LeadId`, `ClientId`, `ProposalId` (newtypes over `Uuid`)
- `Money { minor: i64, currency: Currency }`, with checked arithmetic that rejects mixed currencies
- `PageCursor { created_at, id }` and `Page<T>` (size 50)
- `Actor { Staff, Portal, System }`
- `Clock`, `Error`

## 5. Domain model

### Leads (do this first)

Value objects: `LeadNo`, `PersonName`, `Email`, `Phone`, `LeadStatus`, `EngagementKind`, `AppointmentSlot`.

Invariants taken from the current code:

- First name, last name (1 to 200 chars) and email (contains `@`, at most 320) are required. Phone is at most 40.
- Status is `new`, `contacted`, `qualified`, `converted` or `lost`.
- Only the convert use case can set `converted`. A stage change cannot.
- A converted lead is read-only except for admin, sales manager and marketing manager.
- Reassignment must pick a different officer and writes history. Reason is at most 500 chars.
- A duplicate email or phone in the branch needs explicit confirmation on create and update.
- Auto-assignment picks the `case_officer` in the branch with the fewest `new` leads, skipping absentees; ties go to the lowest ID.
- An officer cannot be double-booked (the database exclusion constraint stays as the final guard).

```rust
// domain/lead.rs (shape, not final code)
pub struct Lead { id: LeadId, branch: BranchId, status: LeadStatus, owner: Option<StaffId>, /* ... */ events: Vec<LeadEvent> }

impl Lead {
    pub fn reassign(&mut self, to: StaffId, reason: Option<Reason>, by: &Editor) -> Result<(), LeadError>;
    pub fn move_to(&mut self, stage: Stage, by: &Editor) -> Result<(), LeadError>;
    pub fn convert(&mut self, client: ClientId, by: &Editor) -> Result<(), LeadError>;
}
```

Events: `LeadCreated`, `LeadAssigned`, `LeadStageChanged`, `LeadConverted`, `LeadDeleted`.

Use cases: `CreateLead`, `UpdateLead`, `DeleteLead`, `AddComment`, `ReassignLead`, `ScheduleAppointment`, `AddEngagement`, `ConvertLead`, `GetLead`.

Ports: `LeadRepository`, `OfficerDirectory`, `AbsenceCalendar`, `LeadNumbers`, `ConversionStore`.

**Conversion stays atomic.** Today one transaction creates the client, copies engagements, writes stage history and audit, and updates the lead. Keep it that way: `ConversionStore::convert` is one port, implemented by an adapter in `app` that writes both contexts in one transaction. Do not split it into eventual consistency.

**Audit stays in the same transaction** as the change it records, including the "viewed" audit on read.

### Proposals

- States: `draft → pending_approval → approved → sent → viewed → negotiation → accepted | rejected | expired`.
- Rejection or a revision request returns to `draft`. `negotiation → sent` needs a new version.
- A sent version is locked and never updated.
- Totals are computed in the domain. All lines and milestones use the version's currency.
- One decision per approval level per version.

Do not assume milestones must sum to the total; confirm that rule first.

### Later contexts

- **Contract:** signed content, client and kind are immutable; a change creates a new version.
- **Invoice and Payment:** integer money; refunds cannot exceed the payment; Stripe webhooks are idempotent.
- **Document:** `uploading → stored | failed`; types with `requires_expiry` need a date; the pipeline order in section 1 is enforced by the use case.
- **Messaging:** no outbound message to an opted-out channel; inbound processing is idempotent.

## 6. Application and API patterns

- One handler per use case: `handle(command, &Actor) -> Result<Dto, UseCaseError>`.
- Authorization happens in the application layer, from a single `AccessPolicy` in `identity`. Replace `lead_scope.rs`, `calendar::authorize` and `manages_leads` with it.
- HTTP mapping (status, code, message) lives in `api`, one `IntoResponse` per context error.
- `api/extract` holds one `AuthenticatedStaff` extractor and one `ClientIp` extractor.
- Notifications and refresh signals react to domain events **after commit**. Use an in-process dispatcher now; move to the `jobs` table only for work that must survive a restart (email, SMS, PDF).
- Reads do not load aggregates. Dashboards and lists use query objects in `reporting` or the context's `infrastructure/read_models.rs`, returning DTOs. GraphQL resolvers only call them.

## 7. Known problems (separate commits, after the move)

Security, fix first:

1. `POST /api/audit/unauthorized` has no authentication, so anyone can write audit rows for any staff ID.
2. GraphQL dashboards check the token but not the role. Any staff member can query finance and system data, and a token without a branch sees every branch.
3. `GET /api/audit` lets officers read the whole branch audit log.
4. Lead get, update, delete and child actions check the branch but not officer ownership, unlike the lead board.
5. Manager rights are looked up across all branches, so a manager in one branch gains them in another.

Data safety:

6. `lead_engagements`, `lead_assignments` and `staff_absences` have no archive trigger, so their deletes are permanent (including cascades).
7. Nothing sets `app.current_user_id`, so `archive_records.deleted_by` is always null. Set it with `set_config(..., true)` inside each write transaction.
8. The archive is a table in the same database. Confirm whether a separate archive database is required.

Correctness:

9. `leadBoard` returns every lead; page it at 50.
10. Lead and client numbers use `MAX + 1` with one retry, which can fail under load. Use a sequence or counter table.
11. Dashboards format money with `$` although seed data is PHP, and add different currencies together.
12. `lead_access` and `calendar::authorize` order roles differently and can choose different branches.

## 8. Phases

| # | Work | Done when |
|---|---|---|
| 0 | Characterization tests for auth, leads, calendar, audit routes against a test database | Tests pass on unchanged code |
| 1 | Workspace, shared kernel types, `api/extract`, remove duplicated helpers | No copied helpers |
| 2 | Rename `auth` to `identity`, add `AccessPolicy` preserving current rules | Login, refresh, logout unchanged |
| 3 | `leads` domain with unit tests (no database) | Every invariant in section 5 is tested |
| 4 | `leads` application and infrastructure; thin `rest/leads.rs` | No SQL in that file |
| 5 | `scheduling`, `notifications`, `platform` audit; calendar and websocket become thin | No SQL in `rest/` or `websocket/` |
| 6 | `reporting`: split `graphql/mod.rs` by department | Same GraphQL schema |
| 7 | Fix section 7 | One test per fix |
| 8 | New contexts as features arrive: proposals, clients, documents, finance, contracts, messaging | Each follows section 4 |

## 9. Definition of done, per context

- Domain tests run without PostgreSQL or Redis.
- `cargo tree -p <context>` shows no `axum`.
- Domain modules import no `sqlx`, `serde` or `redis`. (One crate per context means Cargo cannot enforce this, so add a CI grep.)
- Repositories return domain types, never row structs.
- Every write is scoped by branch and audited.

## 10. Starting prompt for Cursor

> Read `ddd.md`. Do phase 0 only. List the files you plan to touch before editing. Do not change behaviour or existing migrations. Run the checks in section 0 and report the results, then stop.
