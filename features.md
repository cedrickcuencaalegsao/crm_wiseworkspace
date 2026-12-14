# Wise CRM: Features by Role

Feature list for each staff department and for the client, for the Wise CRM rebuild.

**Legend**
- **[Parity]**: exists in the current Wise CRM and must be reproduced first (from the *CRM Features Endorsement*).
- **[New]**: an improvement from the gap analysis or a later decision, built after parity.

---

## 0. Access Model

| Account type | Access |
|---|---|
| **Admin** | Full access to everything |
| **Staff** | Access is limited to the features of their department(s). **A staff member can belong to multiple departments** and sees the union of those features. |
| **Client** | Separate portal login; sees only their own data |

Roles apply per branch. Every operation is authorized on the server.

---

## 1. Features Shared by Every Staff Department

| Feature | Notes |
|---|---|
| Department dashboard **[Parity]** | Each department has its own complete dashboard under the main dashboard |
| Notifications **[Parity]** | In-app notifications, real time |
| Dashboard data export **[New]** | Export to spreadsheet, PDF, or Excel |
| Rankings **[New]** | Shown on the main dashboard and on each department dashboard |
| Tables loaded 50 rows at a time **[New]** | Never all rows; properly indexed |
| Tasks **[New]** | Linked to leads, clients, and proposals |
| Calendar and reminders **[New]** | Personal and team calendars, follow-up reminders |
| Direct Chats **[New]** | WhatsApp, Messenger, email, SMS from the client record; unified inbox |
| MFA and secure sessions **[New]** | Required for all staff |

---

## 2. Marketing

| Feature | Type |
|---|---|
| Dashboard and notifications | Parity |
| Add, update, and view leads | Parity |
| Assign leads to case officer schedules | Parity |
| Lead comments and notes | Parity |
| Reassign leads, with reassignment history | Parity |
| Event management | Parity |
| Lead registration for events | Parity |
| FSW leads management | Parity |
| Web forms and lead capture | New |
| Duplicate lead detection | New |
| Lead import and export | New |

---

## 3. Sales (Sales Manager and Case Officer)

| Feature | Type |
|---|---|
| Dashboard and notifications | Parity |
| Lead listings | Parity |
| Lead assignments | Parity |
| Lead engagements | Parity |
| Top-50 leads | Parity |
| Convert a lead into a client folio | Parity |
| Client profile | Parity |
| Client engagements | Parity |
| Client payments (view) | Parity |
| Client stages | Parity |
| Client documents | Parity |
| Client proposals (study programs and other services), with confirmation | Parity |
| Client contracts | Parity |
| Endorse a client to Accounting and Documentation | Parity |
| Lead scheduling | Parity |
| Lookups: appointments, schools and programs, contracts, payments | Parity |
| Visual Kanban pipeline with custom stages | New |
| Proposal builder, templates, versions, and approvals | New |
| Appointments with conflict detection and booking links | New |
| Follow-up automation (after proposal sent or viewed) | New |

**Sales Manager extras:** reassign leads, approve proposals (multi-level, conditional on price or discount, **[New]**), view team rankings and performance.

---

## 4. Finance (Accounting)

| Feature | Type |
|---|---|
| Dashboard and notifications | Parity |
| Client lookup | Parity |
| Manage payments for confirmed proposals | Parity |
| Manage contracts: initial consultation | Parity |
| Manage contracts: MOA education services | Parity |
| Manage contracts: MOA generic services | Parity |
| Manage contracts: retainer | Parity |
| Invoicing, partial payments, refunds, payment reminders | New |
| Multi-currency (PHP, CAD, EUR, USD, SGD) | New |
| Stripe for direct payments (global access) | New |
| Contract renewals and expiry alerts | New |
| Revenue reports | New |

---

## 5. Documentation (Documentation, Processing, and Admission Officers)

| Feature | Type |
|---|---|
| Dashboard and notifications | Parity |
| Assign clients to admission and processing officers | Parity |
| Client lookups | Parity |
| Proposal and contract lookups | Parity |
| Client notes | Parity |
| Client document management | Parity |
| Client progress and stages | Parity |
| Document expiry tracking (passport, permit, test results) with reminders | New |
| Secure document handling: encrypted storage, watermarked or expiring downloads, access logging | New |
| Image compression, then encryption, then storage on upload | New |
| Application deadline reminders | New |

---

## 6. Admin

| Feature | Type |
|---|---|
| Full access to all modules | Parity |
| Masterlists: document types, stages, programs, schools, lead sources, countries | Parity |
| Manage leads, clients, proposals, payments, contracts | Parity |
| Manage packages and services | Parity |
| Manage users and roles (including staff in multiple departments) | Parity |
| Admin dashboard | New |
| System performance dashboard: requests per second, queued requests, pending requests, error rate, success rate | New |
| Audit logs: who viewed, changed, downloaded, or exported records | New |
| Archive: deleted data moves to an archive database and can be recovered | New |
| Automatic database backup every 3 hours | New |
| Error reporting: detailed email report and SMS alert for every error | New |
| Workflow automation rules | New |
| Public REST API and import/export | New |

---

## 7. Client (Portal)

| Feature | Type |
|---|---|
| Dashboard | Parity |
| Updates and notifications | Parity |
| Look up proposals and contracts | Parity |
| Confirm proposals and contracts | Parity |
| Profile | Parity |
| Engagement history | Parity |
| Payment history | Parity |
| Documents | Parity |
| Proposals and contracts list | Parity |
| Comment on proposals and request revisions | New |
| Accept or reject a proposal, and e-sign | New |
| Upload documents | New |
| Pay directly through Stripe, with payment status in the client's currency | New |
| Multiple languages and regional formats | New |
| Mobile-friendly | New |
| Message the officer from the portal | New |
| Document expiry and appointment reminders | New |

---

## 8. Who Hands Off to Whom

```
Marketing  ->  Sales (lead conversion to client folio)
Sales      ->  Finance and Documentation (endorsement after proposal confirmation)
Finance    ->  contracts and payments recorded on the client folio
Documentation -> stages and documents updated, visible to the client
Client     <->  confirms proposals and contracts in the portal
```

---

## Note on Sources

This list comes from the project README (the *CRM Features Endorsement* parity scope and the gap analysis) and from the decisions recorded for this project. I could not open the "wise crm" Figma file because I don't have its link or file key, so anything that exists only on the Figma boards is not reflected here. Send me the file URL and I'll compare it and update this list.
