# Wise CRM — Backend Architecture

> Instructions for AI coding assistants (Cursor, Claude Code, Copilot, etc.). Follow this document when generating or changing backend code. If a request conflicts with it, say so before deviating.
>
> Source: the Figma file "wise crm", boards **Project File Structure (02 Backend)**, **System Design**, **PostgreSQL Schema Design**, **Object Upload Pipeline**. Items marked **(to confirm)** are open decisions in Figma; do not invent an answer, ask.

**Scope:** backend only. DDD applies to the backend, never to the frontend (Dioxus).
**Context:** parity-first rebuild of the PHP Wise CRM (source code unavailable). Build from requirements.

---

## 1. Stack (fixed)

| Concern | Choice |
|---|---|
| Language | Rust, Tokio |
| HTTP | Axum |
| Database | PostgreSQL (SQLx, compile-time checked queries and migrations) |
| Records and actions | REST with an OpenAPI contract |
| Dashboards and rankings | GraphQL (schema, resolvers, loaders) |
| Report export | Separate **report-export-service** over gRPC (PDF, Excel .xlsx, CSV) |
| Real time | SSE or WebSocket |
| Files | Company server storage is the main store; S3 is optional only |
| Payments | Stripe (hosted Checkout, signed webhooks) |
| Jobs | PostgreSQL-backed queue and a worker binary |
| Observability | `tracing`, Prometheus-compatible metrics, Sentry-style error tracking |
| Frontend (context) | Dioxus (Rust/WASM). No Next.js |

No new dependencies, protocols, or services without a stated reason.

## 2. Style: DDD Modular Monolith

One Axum application built from **bounded contexts, one crate each** in a Cargo workspace. **Every crate is a compile-time boundary.** Inside a context the code is layered as `domain`, `application`, `infrastructure`. The `api` crate turns HTTP into use cases. Migrations follow the contexts.

### Dependency rules (enforce in code review and an architecture test)

1. `domain` imports nothing except `shared_kernel`. Pure business rules: no database, no HTTP.
2. `application` depends on `domain`. Public interface of a context is the application layer only.
3. `infrastructure` implements the domain's ports (repository traits). SQLx lives here.
4. The `api` and `app` crates depend on the contexts. **A context never depends on them.**
5. Contexts never import each other's domain. They call each other through **application ports** or react to **domain events**, and refer to each other's data **by id only**.
6. **One aggregate per transaction.**
7. Domain events are saved with the data (**outbox**) and handled by the worker.
8. `reporting` is read-only and may query across contexts.
9. Database rows and domain types are separate. Never expose a DB model or domain entity as an API contract; use DTOs.
10. Authorization (role + branch) is enforced server-side for every operation, in REST, GraphQL, and gRPC alike.
11. Lists return **at most 50 rows**.

## 3. Repository Layout

```
wise-crm/
├── backend/                  # Rust workspace (this document)
├── report-export-service/    # Rust gRPC service: PDF, Excel, CSV
├── frontend/                 # Dioxus (out of DDD scope)
├── shared/                   # Rust crate: API contract types and validation rules
├── proto/report_export.proto # gRPC contract shared by API and export service
├── infra/                    # docker-compose.yml, nginx/, monitoring/, backup/
├── scripts/migrate-old-crm/  # import scripts, validation and reconciliation reports
├── docs/                     # adr/, domain/{ubiquitous-language,context-map,aggregates}.md, architecture/, runbooks/
├── .github/workflows/
├── Cargo.toml
└── .env.example
```

### Backend workspace

```
backend/
├── Cargo.toml
├── migrations/
│   ├── 0001_identity.sql      ├── 0008_documents.sql
│   ├── 0002_reference.sql     ├── 0009_messaging.sql
│   ├── 0003_leads.sql         ├── 0010_planning.sql
│   ├── 0004_clients.sql       ├── 0011_automation.sql
│   ├── 0005_proposals.sql     ├── 0012_audit.sql
│   ├── 0006_contracts.sql     └── 0013_reporting.sql
│   └── 0007_finance.sql
├── crates/
│   ├── shared_kernel/         # ids.rs money.rs time.rs page.rs event.rs error.rs actor.rs
│   ├── identity/  reference/  leads/  clients/  proposals/  contracts/
│   ├── finance/  documents/  messaging/  planning/  automation/  audit/  reporting/
│   ├── infrastructure/        # database/ storage/ jobs/ providers/ notifications/ telemetry/
│   ├── api/                   # rest/ graphql/ grpc_client/ sse/ websocket/ webhooks/ middleware/
│   └── app/                   # main_api.rs main_worker.rs config.rs wiring.rs
└── tests/                     # authorization/ api/ webhooks/ integration/
```

Migrations: SQLx, one file per **bounded context** (each file holds that context's tables and their indexes). Migrations are safe for rolling deploys: add first, switch the code, remove later.

### Shared kernel (keep it very small)

| File | Contents |
|---|---|
| `ids.rs` | Typed ids: `UserId`, `BranchId`, `ClientId`, ... (UUIDv7) |
| `money.rs` | Money as `i64` minor units plus a 3-letter currency |
| `time.rs` | UTC instants, time zones, a `Clock` trait |
| `page.rs` | Keyset page of 50 rows, cursors |
| `event.rs` | `DomainEvent` trait and event envelope |
| `error.rs` | Domain and application error types |
| `actor.rs` | Actor, roles, permissions, branch scope |

### Inside one bounded context (pattern: `proposals`, copy it)

```
crates/proposals/
├── Cargo.toml
├── src/
│   ├── lib.rs
│   ├── domain/
│   │   ├── proposal.rs      # aggregate root and status rules
│   │   ├── version.rs       # ProposalVersion, immutable once sent
│   │   ├── item.rs          # line items, payment milestones
│   │   ├── approval.rs      # approval policy and decisions
│   │   ├── values.rs        # value objects: ProposalNumber, Discount
│   │   ├── events.rs        # ProposalSent, ProposalAccepted, ...
│   │   ├── services.rs      # domain services: pricing, approval routing
│   │   └── repository.rs    # repository traits (ports)
│   ├── application/
│   │   ├── commands/        # CreateProposal, SubmitForApproval, SendProposal, ...
│   │   ├── queries/         # ListProposals (50 rows), GetProposal
│   │   ├── handlers.rs      # one handler per command or query, one transaction
│   │   ├── dto.rs
│   │   └── ports.rs         # interfaces to other contexts and services
│   └── infrastructure/
│       ├── pg_repository.rs # SQLx, one repository per aggregate root
│       ├── read_models.rs   # SQL for list and detail queries
│       ├── mappers.rs       # rows <-> aggregates
│       └── acl.rs           # anti-corruption layer for other contexts/providers
└── tests/                   # domain unit tests; use-case tests with fake repositories
```

Generic contexts (`identity`, `reference`, `audit`) may use thinner layers. DDD pays off most in the core contexts.

### Where each DDD idea lives

| Idea | Location |
|---|---|
| Bounded context | one crate under `crates/` |
| Ubiquitous language | `docs/domain/ubiquitous-language.md` and the same names in code (client folio, endorsement, parity) |
| Aggregate root | `domain/<name>.rs`, the only door into its group of objects |
| Entity | `domain/`, owned by its aggregate |
| Value object | `domain/values.rs` (shared ones in `shared_kernel`) |
| Domain event | `domain/events.rs`, saved with the data (outbox) |
| Domain service | `domain/services.rs` |
| Repository | trait in `domain/repository.rs`, impl in `infrastructure/pg_repository.rs` |
| Use case | `application/commands`, `queries`, `handlers.rs` |
| Anti-corruption layer | `infrastructure/acl.rs` (for example finance's view of Stripe) |
| Read model | `infrastructure/read_models.rs`; cross-context views in `reporting` |

## 4. Context Map

| Context (crate) | Type | Owns (aggregate roots) | Works with |
|---|---|---|---|
| `proposals` | CORE | Proposal (versions, items, milestones, approvals, links, comments), ProposalTemplate | Clients upstream; contracts and finance downstream; messaging sends notices |
| `clients` | CORE | Client (applicants, stage history, notes, assignments), Case | Leads upstream; proposals and documents downstream |
| `leads` | CORE | Lead (assignments, comments), MarketingEvent (registrations) | Hands a converted lead to clients; messaging for follow-ups |
| `contracts` | SUPPORTING | Contract (versions, signatures), ContractTemplate | Proposals upstream; finance downstream; documents keep signature evidence |
| `finance` | SUPPORTING | Invoice (items), Payment (refunds) | Contracts and proposals upstream; Stripe behind an ACL |
| `documents` | SUPPORTING | StoredFile, ClientDocument, ExportJob | Open upload/download service used by many |
| `messaging` | SUPPORTING | Conversation (messages, attachments), Channel, MessageTemplate, Consent | Providers behind ACLs; listens to other contexts' events |
| `planning` | SUPPORTING | Calendar (events, attendees), Task, Reminder, Notification, BookingLink | Listens to events from many contexts |
| `automation` | SUPPORTING | WorkflowRule (runs), Job, ScheduledJob | Reacts to domain events, starts commands in other contexts |
| `reporting` | SUPPORTING | none: read models only | Reads every context, never writes |
| `identity` | GENERIC | User (sessions, MFA, branch roles), Role, PortalAccount, Branch | Upstream of everyone via a published language |
| `reference` | GENERIC | Country, Currency, DocumentType, Stage, Program, Service, Package, LeadSource | Upstream of everyone |
| `audit` | GENERIC | AuditEntry, ArchivedRecord | Subscribes to events from every context |

The core/supporting/generic labels are a proposal in Figma **(to confirm)**.

## 5. API Layer (`crates/api`)

| Module | Role |
|---|---|
| `rest/` | REST routes with an OpenAPI contract (records and actions) |
| `graphql/` | Dashboards and rankings: schema, resolvers, batch loaders (avoid N+1); depth and complexity limits |
| `grpc_client/` | Calls the report export service |
| `sse/`, `websocket/` | Live notifications, inbox, approval status, dashboard widgets |
| `webhooks/` | Provider webhooks (Stripe, WhatsApp, ...): signature-verified and idempotent |
| `middleware/` | Authentication, branch scope, rate limits, request ids, secure headers, audit |

### Access model
- Three separate access types: **client** (portal), **staff**, **admin**. Separate auth flows and token audiences. MFA for staff and admin.
- A **staff user can belong to multiple departments**; roles apply **per branch** (`user_branch_roles`). Departments: Marketing, Sales, Finance/Accounting, Documentation, Admin.
- Every business table has `branch_id`, and every query filters by it. PostgreSQL row-level security as a second guard is proposed **(to confirm)**.

### Composition root (`crates/app`)
`main_api.rs` starts the API and wires every context. `main_worker.rs` starts the job worker and event handlers. `config.rs` reads environment, secret references, feature flags. `wiring.rs` builds repositories and handlers and injects them.

## 6. Infrastructure (`crates/infrastructure`)

| Module | Contents |
|---|---|
| `database/` | Pool, transactions, outbox, keyset paging helper |
| `storage/` | `Storage` trait: `company_server.rs` (main), `s3.rs` (optional) |
| `jobs/` | Job queue, worker loop, scheduler (including the 3-hourly backup) |
| `providers/` | WhatsApp, Messenger, email, SMS, Stripe adapters |
| `notifications/` | Email and SMS senders for team error alerts |
| `telemetry/` | tracing, metrics, error reporter |

Instances times pool size must stay under the PostgreSQL connection limit.

## 7. Performance Rules ("blazingly fast", CEO requirement)

1. **Every table loads 50 rows at a time. No endpoint or GraphQL field returns all rows.**
2. **Server-side keyset paging:** paging, sorting, and filtering run in the database; cursors use indexed columns. Index shape: `(filters, created_at DESC, id DESC)`.
3. **Every table is indexed** for its filters, sorts, joins, and **every foreign key**. Partial indexes for open states. `pg_trgm` GIN for name search, `citext` for emails. Check with `EXPLAIN`.
4. Dashboards: **one GraphQL query per dashboard** returns every widget. Rankings are computed in the database from indexed data (materialized views in `reporting`), in the same query, filtered by role and branch.
5. Heavy work (PDFs, exports, notifications, messages, reminders) runs in the worker or the export service, never in a request handler.
6. Measure, do not assume: k6 load tests before launch, p95 latency dashboard and alerts.

## 8. Database Conventions (PostgreSQL)

- Schemas: `iam`, `ref`, `crm`, `sales`, `contracts`, `finance`, `docs`, `comms`, `planning`, `ops`, `audit`, `archive` (separate database or schema, **to confirm**).
- `id uuid` on every table, generated in the app as **UUIDv7** (ADR to confirm). Composite keys only on join tables.
- `created_at` and `updated_at` as `timestamptz` (UTC) on every table.
- Money: `bigint` minor units plus `currency char(3)`. Reference an `exchange_rates` row when converting; never assume.
- Naming: snake_case, plural table names, FKs named `<table>_id`, enum-like values as `text` with a `CHECK` or a masterlist table.
- **Immutable versions:** template, proposal, and contract versions are insert-only once sent or signed; a change creates a new `version_no`.
- **Optimistic locking:** `version int` on records many people edit (leads, clients, proposals).
- Sensitive data (passport numbers, credentials) encrypted (`bytea`); document access by role at field level. Never log tokens, passwords, document contents, or message bodies.
- Features used: `jsonb`, `citext`, `pg_trgm`, partial and expression indexes, `EXCLUDE` constraint for overlapping appointments, audit log partitioning, materialized views, `LISTEN/NOTIFY`, `SKIP LOCKED` job queue.
- Cross-context foreign keys: keep them for integrity, but code never joins across contexts **(to confirm)**.

### Context to schema map

| Migration | Schema | Context | Main tables |
|---|---|---|---|
| 0001_identity | iam | identity | users, roles, permissions, branches, user_branch_roles, sessions, MFA, portal accounts |
| 0002_reference | ref | reference | countries, currencies, document types, stages, programs, schools, services, packages, lead sources |
| 0003_leads | crm | leads | leads, lead_assignments, lead_comments, marketing_events, engagements |
| 0004_clients | crm | clients | clients, client_applicants, cases, client_assignments, client_stage_history, client_notes |
| 0005_proposals | sales | proposals | proposals, proposal_versions, items, milestones, approvals, comments, links, endorsements |
| 0006_contracts | contracts | contracts | contracts, contract_versions, signatures |
| 0007_finance | finance | finance | invoices, invoice_items, payments, refunds, webhook_events |
| 0008_documents | docs | documents | files, client_documents, export_jobs |
| 0009_messaging | comms | messaging | channels, conversations, messages, templates, consents |
| 0010_planning | planning | planning | calendars, calendar_events, tasks, reminders, notifications, booking links |
| 0011_automation | ops | automation | workflow rules and runs, jobs, scheduled_jobs, error_reports, error_notifications |
| 0012_audit | audit | audit | audit_log (partitioned), archived_records |
| 0013_reporting | views | reporting | materialized views for dashboards and rankings |

## 9. Upload Pipeline (strict order, never reorder)

| # | Stage | Where | What |
|---|---|---|---|
| 1 | **Compress** | Uploader's browser | Images resized and re-encoded; PDFs and documents skip it. If compression fails, upload the original if under the size limit, else ask for a retake. |
| 2 | **Encrypt** | API, before anything is written | New random key per file, **AES-256-GCM**; the data key is wrapped by a master key held outside the database. Only encrypted bytes are ever saved. |
| 3 | **Put on the server** | Company server storage | Write the encrypted file under a generated storage key, then **read back and verify size and checksum**. |
| 4 | **Update the database** | PostgreSQL, **one transaction** | `files` becomes `active` (wrapped key ref, original and stored size, checksum, compression info); link `client_documents` (type, expiry); write the audit entry; queue the notification. |
| 5 | **Notify the uploader** | Worker + SSE | In-app notification and live update. A failed delivery is retried; the upload stays successful. |

Rules:
- Write the object first, then the database. The CRM never lists a file that is not on the server.
- Create a `files` row with status `uploading` and a unique `upload_id` first, so retries reuse the record (no duplicates). The checksum flags the same file uploaded twice for the same client and document type.
- Status flow: `uploading` → `stored` → `active`; on failure `failed` → cleanup job → `removed`. Only `active` files appear in the CRM.
- API re-checks type, size, role, and branch; never trust the browser.
- If the transaction fails: roll back and remove the stored object (or let the cleanup job do it). An **orphan cleanup job** removes stored objects without an active record and stale `uploading` rows.
- Add to `files`: `encryption_key_id`, `wrapped_data_key`, `cipher`, `nonce`, `upload_id` (unique), status values above.
- Downloads: authorized, short-lived signed links, access-logged.
- **To confirm:** encrypt on the API (Option A, recommended) vs in the browser; master key location and rotation; resumable chunked uploads; malware scan (`quarantined` status); keeping untouched originals of sensitive documents; thumbnails.
- Note: Figma places compression in the **browser**. A Rust image compressor crate (`imgc`) is planned; if it is used server-side instead, update this section and the Figma board first.

## 10. Delete, Archive, Backup

- **No hard deletes and no `deleted_at` flags.** Delete flow: authorize → copy the record and its related rows to `archived_records` (with who, when, why) → remove from main tables **only after the archive copy is confirmed** → audit entry. Files stay on the company server, marked archived **(to confirm)**. Archived records disappear from lists and searches.
- **Restore** (admin, reason required): copy back with the original ids and links, mark the archive entry restored, write an audit entry.
- If the archive is a separate database, the move cannot be one transaction: implement it as a two-step, retry-safe job **(to confirm)**.
- **Backup every 3 hours** via a durable scheduled job; copy to a second location; verify; run restore drills; alert by email or Slack if a backup is missed. Retention and whether backups include the archive: **(to confirm)**.

## 11. Dashboards, Exports, Rankings

- A main dashboard plus a **complete dashboard per department** (Marketing, Sales, Finance, Documentation, Admin), fetched through GraphQL. Widget lists are confirmed with each department.
- **Rankings** on the main dashboard and on each department dashboard (for example case officers by conversions), filtered by role and branch. Who may see staff rankings: **(to confirm)**.
- **Export flow:** staff clicks export → API authorizes and validates role, branch, filters → gRPC request to `report-export-service` → it reads with read-only indexed queries over the **full filtered data set** (not just 50 rows) → builds PDF, Excel (.xlsx), or CSV → stores the file on company server storage → audit entry → API returns a **short-lived signed link** and a live notice.
- `report-export-service/`: `main.rs`, `server.rs`, `reports/`, `data/`, `storage/`, `templates/`, `build.rs` generating code from `proto/`. Golden-file tests per format.

## 12. System Performance and Error Reporting

- **Performance dashboard** (admin, GraphQL + live SSE): requests per second, queued requests, pending requests, error rate, success rate, counted over a short rolling window. Alert thresholds on error rate and queue depth.
- **Every error reaches the team:** capture request id and stack trace (no secrets or contents); group duplicates into one error with a count; **email = detailed report** (error id, request id, endpoint, time, count, stack trace, link) to the engineering list; **SMS = short alert** for critical errors, outages, and error-rate spikes to on-call contacts. Severity levels and recipients: **(to confirm)**.

## 13. Payments (Stripe)

- Every direct payment to the CRM goes through Stripe's hosted Checkout. **The CRM never sees or stores card numbers.**
- Flow: create a Checkout Session (amount, currency, invoice id, **idempotency key**, pending `payments` row) → client pays on Stripe → **signed webhook** → verify signature and de-duplicate in `webhook_events` → one transaction: confirm payment (Stripe ids, fee, net), set invoice paid or partially paid, audit entry → worker notifies (receipt, Accounting, dashboards). **The webhook, not the browser, decides an invoice is paid.**
- Refunds: role check and approval, reason recorded, Stripe refund API with an idempotency key, record on webhook.
- Daily reconciliation job pulls Stripe balance transactions and matches payments (fee, net, payout). Disputes set a status and alert Accounting.
- Store: Stripe ids, minor-unit amounts plus currency, status, fee, net.
- **To confirm:** Stripe availability for the company's registered country; offline payments (bank transfer, cash) stay manual.

## 14. Domain Events

Saved with the data (outbox), published after commit, handled by the worker with retries. Examples: `LeadConverted`, `LeadReassigned`, `ProposalSent`, `ProposalAccepted`, `ContractSigned`, `PaymentConfirmed`, `FileActivated`, `ClientEndorsed`, `RecordArchived`, `RecordRestored`.

## 15. Errors

Typed domain errors (`thiserror`) map to application errors, and the API layer maps them to correct status codes: 401, 403, 404, 409, 422. Never return a 500 for an expected failure. The old system randomly returned 404 and 500, which is a reason for this rebuild. Unexpected errors go to the reporter (section 12).

## 16. Testing

- Domain unit tests, no I/O.
- Use-case tests with fake repositories.
- `tests/authorization/`: role and branch isolation.
- `tests/api/`: REST and GraphQL contract tests.
- `tests/webhooks/`: signature and idempotency tests.
- `tests/integration/`: cross-context flows (lead → client → proposal → contract → payment) against a real PostgreSQL.
- Upload pipeline order and failure-cleanup tests; golden-file tests in the export service; an architecture test that checks the layer and crate dependency rules.

## 17. Rules for AI Assistants

1. Put code in the right crate and layer. No business logic in `api` handlers or SQL.
2. `domain` never imports SQLx, Axum, Serde-for-transport, or another context.
3. Cross-context access goes through application ports or domain events, by id only.
4. Every list is keyset paged at 50 rows. Every new table ships with its indexes (every FK, filter, and sort column) in the same migration.
5. Never hard-delete; archive. Never overwrite sent proposals or signed contracts; create a new version.
6. Keep the upload pipeline order exactly as in section 9.
7. Money is minor units plus currency; time is UTC.
8. Authorize every operation server-side with role and branch.
9. Do not present mock or placeholder behavior as complete; label it clearly.
10. When something is marked **(to confirm)**, ask instead of deciding.
11. Report what changed, what was tested, and what remains.
