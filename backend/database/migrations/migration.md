# Wise CRM: Database Migrations (PostgreSQL)

One section per migration file, grouped by category. Copy each block into `backend/migrations/<file name>`. Files run in numeric order.

## Conventions

- **IDs:** `UUID` primary keys (`gen_random_uuid()`), except `audit_logs` (bigint identity).
- **Time:** `TIMESTAMPTZ`, stored in UTC. `updated_at` is maintained by a trigger.
- **Money:** integer minor units (`*_minor BIGINT`) plus an explicit `currency CHAR(3)`.
- **Paging:** every list screen loads 50 rows at a time with keyset paging, so list tables have a `(scope, created_at DESC, id DESC)` index. Example:
  ```sql
  SELECT * FROM leads
  WHERE branch_id = $1 AND (created_at, id) < ($2, $3)
  ORDER BY created_at DESC, id DESC
  LIMIT 50;
  ```
- **Deleting:** a `BEFORE DELETE` trigger copies the row into `archive_records` first, so nothing is lost. To use a separate archive database, replace that trigger's insert with a job that ships the row.
- **Access:** staff and clients live in separate tables (`staff_users`, `portal_users`). Staff get roles per department and branch through `staff_assignments`.
- **Immutability:** locked proposal versions and signed contracts cannot be edited. Changes create a new version.
- **Column comments:** every column has a comment above it with its purpose, followed by its definition (type, whether it is required, defaults, references and allowed values).

## File Index

| Category | Files |
|---|---|
| Foundation | 0001 |
| Identity and access (staff) | 0002 to 0010 |
| Masterlists | 0011 to 0020 |
| Partner institutions | 0066 |
| Marketing and leads | 0021 to 0026 |
| Clients and documents | 0027 to 0036 |
| Proposals | 0037 to 0044 |
| Contracts | 0045 to 0046 |
| Finance | 0047 to 0051 |
| Messaging | 0052 to 0055 |
| Calendar and tasks | 0056 to 0057 |
| Platform | 0058 to 0062 |
| Archive and triggers | 0063 to 0065 |

---

# Foundation

### 0001_extensions_and_functions.sql

```sql
CREATE EXTENSION IF NOT EXISTS pgcrypto;
CREATE EXTENSION IF NOT EXISTS citext;      -- case-insensitive emails
CREATE EXTENSION IF NOT EXISTS pg_trgm;     -- fast name search
CREATE EXTENSION IF NOT EXISTS btree_gist;  -- no double-booking

CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger AS $$
BEGIN
  NEW.updated_at = now();
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;
```

---

# Identity and Access (Staff)

### 0002_create_branches.sql

```sql
CREATE TABLE branches (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Short unique branch code used in references and filters.
  -- Definition: CITEXT, required, unique.
  code        CITEXT NOT NULL UNIQUE,

  -- Display name of the branch.
  -- Definition: TEXT, required.
  name        TEXT NOT NULL,

  -- ISO 2-letter code of the country the branch operates in.
  -- Definition: CHAR(2), required, default 'PH'.
  country_code CHAR(2) NOT NULL DEFAULT 'PH',

  -- IANA time zone used to show times for this branch.
  -- Definition: TEXT, required, default 'Asia/Manila'.
  timezone    TEXT NOT NULL DEFAULT 'Asia/Manila',

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active   BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

### 0003_create_departments.sql

```sql
CREATE TABLE departments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Stable machine-readable department key (marketing, sales, accounting, documentation).
  -- Definition: CITEXT, required, unique.
  code        CITEXT NOT NULL UNIQUE,   -- marketing, sales, accounting, documentation, ...

  -- Display name of the department.
  -- Definition: TEXT, required.
  name        TEXT NOT NULL,

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active   BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

### 0004_create_roles.sql

```sql
CREATE TABLE roles (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Stable machine-readable role key (admin, sales_manager, case_officer, accounting).
  -- Definition: CITEXT, required, unique.
  code        CITEXT NOT NULL UNIQUE,   -- admin, sales_manager, case_officer, accounting, ...

  -- Display name of the role.
  -- Definition: TEXT, required.
  name        TEXT NOT NULL,

  -- What the role is for and what it can do.
  -- Definition: TEXT, optional.
  description TEXT,

  -- Marks built-in roles so they cannot be edited or removed from the admin screen.
  -- Definition: BOOLEAN, required, default FALSE.
  is_system   BOOLEAN NOT NULL DEFAULT FALSE,  -- protects built-in roles

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

### 0005_create_permissions.sql

```sql
CREATE TABLE permissions (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Permission key checked by the backend on every request, for example lead.read.
  -- Definition: TEXT, required, unique.
  code        TEXT NOT NULL UNIQUE,     -- 'lead.read', 'payment.approve', 'client.document.read'

  -- Feature area the permission belongs to. Used to group permissions in the admin screen.
  -- Definition: TEXT, required.
  module      TEXT NOT NULL,

  -- Plain-language meaning of the permission.
  -- Definition: TEXT, optional.
  description TEXT
);
CREATE INDEX idx_permissions_module ON permissions (module);
```

### 0006_create_role_permissions.sql

```sql
CREATE TABLE role_permissions (
  -- Role that receives the permission.
  -- Definition: UUID, required, references roles(id), deleted together with the parent row.
  role_id       UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,

  -- Permission granted to the role.
  -- Definition: UUID, required, references permissions(id), deleted together with the parent row.
  permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
  PRIMARY KEY (role_id, permission_id)
);
CREATE INDEX idx_role_permissions_permission ON role_permissions (permission_id);
```

### 0007_create_staff_users.sql

```sql
CREATE TABLE staff_users (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Login email. Unique and not case sensitive.
  -- Definition: CITEXT, required, unique.
  email              CITEXT NOT NULL UNIQUE,

  -- Hashed password. The plain password is never stored.
  -- Definition: TEXT, required.
  password_hash      TEXT NOT NULL,

  -- Person's given name.
  -- Definition: TEXT, required.
  first_name          TEXT NOT NULL,

  -- Person's middle name. Optional because not everyone has one.
  -- Definition: TEXT, optional.
  middle_name          TEXT,

  -- Person's family name.
  -- Definition: TEXT, required.
  last_name          TEXT NOT NULL,

  -- Staff contact phone number.
  -- Definition: TEXT, optional.
  phone              TEXT,

  -- Account state: invited (not yet activated), active, or suspended (login blocked).
  -- Definition: TEXT, required, default 'invited', allowed values: invited, active, suspended.
  status             TEXT NOT NULL DEFAULT 'invited'
                     CHECK (status IN ('invited','active','suspended')),

  -- Whether multi-factor authentication is switched on for this account.
  -- Definition: BOOLEAN, required, default FALSE.
  mfa_enabled        BOOLEAN NOT NULL DEFAULT FALSE,

  -- Number of failed logins in a row. Used to lock the account after too many attempts.
  -- Definition: INT, required, default 0.
  failed_login_count INT NOT NULL DEFAULT 0,

  -- If set and in the future, logins are refused until this time.
  -- Definition: TIMESTAMPTZ, optional.
  locked_until       TIMESTAMPTZ,

  -- When the user last logged in successfully.
  -- Definition: TIMESTAMPTZ, optional.
  last_login_at      TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_staff_users_status ON staff_users (status);
CREATE INDEX idx_staff_users_name_trgm ON staff_users USING gin ((first_name || ' ' || last_name) gin_trgm_ops);
CREATE INDEX idx_staff_users_last_first ON staff_users (last_name, first_name);
```

### 0008_create_staff_assignments.sql

A staff member can have many rows: one per department, role and branch.

```sql
CREATE TABLE staff_assignments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Staff member receiving the assignment.
  -- Definition: UUID, required, references staff_users(id), deleted together with the parent row.
  staff_id      UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,

  -- Department the staff member works in.
  -- Definition: UUID, required, references departments(id).
  department_id UUID NOT NULL REFERENCES departments(id),

  -- Role the staff member holds inside that department.
  -- Definition: UUID, required, references roles(id).
  role_id       UUID NOT NULL REFERENCES roles(id),

  -- Branch where the assignment applies.
  -- Definition: UUID, required, references branches(id).
  branch_id     UUID NOT NULL REFERENCES branches(id),

  -- Marks the default department and role used right after login. Only one per staff member.
  -- Definition: BOOLEAN, required, default FALSE.
  is_primary    BOOLEAN NOT NULL DEFAULT FALSE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (staff_id, department_id, role_id, branch_id)
);
CREATE INDEX idx_staff_assignments_staff ON staff_assignments (staff_id);
CREATE INDEX idx_staff_assignments_dept_role ON staff_assignments (department_id, role_id);
CREATE INDEX idx_staff_assignments_branch ON staff_assignments (branch_id);
CREATE UNIQUE INDEX uq_staff_assignments_primary ON staff_assignments (staff_id) WHERE is_primary;
```

### 0009_create_staff_mfa_factors.sql

```sql
CREATE TABLE staff_mfa_factors (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Staff member who owns the factor.
  -- Definition: UUID, required, references staff_users(id), deleted together with the parent row.
  staff_id         UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,

  -- Type of second factor: authenticator app (totp), security key (webauthn) or recovery code.
  -- Definition: TEXT, required, allowed values: totp, webauthn, recovery_code.
  kind             TEXT NOT NULL CHECK (kind IN ('totp','webauthn','recovery_code')),

  -- Encrypted secret, key or recovery code hash for the factor.
  -- Definition: BYTEA, required.
  secret_encrypted BYTEA NOT NULL,

  -- When the factor was confirmed. Empty means set up but not yet active.
  -- Definition: TIMESTAMPTZ, optional.
  verified_at      TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_staff_mfa_staff ON staff_mfa_factors (staff_id);
```

### 0010_create_staff_sessions.sql

```sql
CREATE TABLE staff_sessions (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Staff member who owns the session.
  -- Definition: UUID, required, references staff_users(id), deleted together with the parent row.
  staff_id             UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,

  -- Hash of the refresh token. Only the hash is stored, never the token itself.
  -- Definition: TEXT, required, unique.
  refresh_token_hash   TEXT NOT NULL UNIQUE,

  -- Department the staff member is currently working in (the department switcher).
  -- Definition: UUID, optional, references departments(id).
  active_department_id UUID REFERENCES departments(id),

  -- IP address the request came from, kept for security review.
  -- Definition: INET, optional.
  ip_address           INET,

  -- Browser or device identifier sent with the request.
  -- Definition: TEXT, optional.
  user_agent           TEXT,

  -- When the session can no longer be refreshed.
  -- Definition: TIMESTAMPTZ, required.
  expires_at           TIMESTAMPTZ NOT NULL,

  -- When the row was cancelled early. Empty means still valid.
  -- Definition: TIMESTAMPTZ, optional.
  revoked_at           TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_staff_sessions_staff ON staff_sessions (staff_id) WHERE revoked_at IS NULL;
CREATE INDEX idx_staff_sessions_expiry ON staff_sessions (expires_at);
```

---

# Masterlists

### 0011_create_countries.sql

```sql
CREATE TABLE countries (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Official 2-letter country code (ISO 3166-1 alpha-2).
  -- Definition: CHAR(2), required, unique.
  iso2       CHAR(2) NOT NULL UNIQUE,

  -- Country name shown in forms.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- International phone prefix, for example +63.
  -- Definition: TEXT, optional.
  dial_code  TEXT,

  -- Marks countries that clients can be moved to.
  -- Definition: BOOLEAN, required, default FALSE.
  is_destination BOOLEAN NOT NULL DEFAULT FALSE,

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active  BOOLEAN NOT NULL DEFAULT TRUE
);
CREATE INDEX idx_countries_name_trgm ON countries USING gin (name gin_trgm_ops);
```

### 0012_create_document_types.sql

```sql
CREATE TABLE document_types (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Stable machine-readable key (passport, permit, ielts).
  -- Definition: CITEXT, required, unique.
  code             CITEXT NOT NULL UNIQUE,

  -- Display name of the document type.
  -- Definition: TEXT, required.
  name             TEXT NOT NULL,

  -- If true, uploads of this type must have an expiry date, which drives reminders.
  -- Definition: BOOLEAN, required, default FALSE.
  requires_expiry  BOOLEAN NOT NULL DEFAULT FALSE,   -- passport, permit, test results

  -- If true, the document gets strict access control and extra logging.
  -- Definition: BOOLEAN, required, default FALSE.
  is_sensitive     BOOLEAN NOT NULL DEFAULT FALSE,   -- strict access and logging

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active        BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

### 0013_create_stages.sql

```sql
CREATE TABLE stages (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Whether the stage is used in the lead pipeline or the client process.
  -- Definition: TEXT, required, allowed values: lead, client.
  scope         TEXT NOT NULL CHECK (scope IN ('lead','client')),

  -- Stable machine-readable stage key, unique within its scope.
  -- Definition: CITEXT, required.
  code          CITEXT NOT NULL,

  -- Display name of the stage.
  -- Definition: TEXT, required.
  name          TEXT NOT NULL,

  -- Position of the stage in the pipeline or Kanban board.
  -- Definition: INT, required, default 0.
  sort_order    INT NOT NULL DEFAULT 0,

  -- Department that owns work in this stage. Optional.
  -- Definition: UUID, optional, references departments(id).
  department_id UUID REFERENCES departments(id),

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active     BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (scope, code)
);
CREATE INDEX idx_stages_scope_order ON stages (scope, sort_order);
```

### 0014_create_schools.sql

```sql
CREATE TABLE schools (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- School name.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- Country where the school is.
  -- Definition: UUID, optional, references countries(id).
  country_id UUID REFERENCES countries(id),

  -- City where the school is.
  -- Definition: TEXT, optional.
  city       TEXT,

  -- School website address.
  -- Definition: TEXT, optional.
  website    TEXT,

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active  BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_schools_country ON schools (country_id);
CREATE INDEX idx_schools_name_trgm ON schools USING gin (name gin_trgm_ops);
```

### 0015_create_programs.sql

```sql
CREATE TABLE programs (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- School that offers the program.
  -- Definition: UUID, required, references schools(id).
  school_id       UUID NOT NULL REFERENCES schools(id),

  -- Program name.
  -- Definition: TEXT, required.
  name            TEXT NOT NULL,

  -- Study level, for example diploma, bachelor or master.
  -- Definition: TEXT, optional.
  level           TEXT,                      -- diploma, bachelor, master, ...

  -- Length of the program in months.
  -- Definition: INT, optional.
  duration_months INT,

  -- Tuition fee in minor units (for example cents) to avoid rounding errors.
  -- Definition: BIGINT, optional, must satisfy tuition_minor >= 0.
  tuition_minor   BIGINT CHECK (tuition_minor >= 0),

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), optional, must be a 3-letter uppercase code.
  currency        CHAR(3) CHECK (currency ~ '^[A-Z]{3}$'),

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active       BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_programs_school ON programs (school_id);
CREATE INDEX idx_programs_name_trgm ON programs USING gin (name gin_trgm_ops);
```

### 0016_create_lead_sources.sql

```sql
CREATE TABLE lead_sources (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Stable machine-readable source key.
  -- Definition: CITEXT, required, unique.
  code       CITEXT NOT NULL UNIQUE,

  -- Display name, for example Facebook, Walk-in or Education Fair.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active  BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

### 0017_create_services.sql

```sql
CREATE TABLE services (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Stable machine-readable service key.
  -- Definition: CITEXT, required, unique.
  code                CITEXT NOT NULL UNIQUE,

  -- Service name shown in proposals.
  -- Definition: TEXT, required.
  name                TEXT NOT NULL,

  -- Free-text explanation shown to staff.
  -- Definition: TEXT, optional.
  description         TEXT,

  -- Suggested price in minor units. Can be changed per proposal.
  -- Definition: BIGINT, optional, must satisfy default_price_minor >= 0.
  default_price_minor BIGINT CHECK (default_price_minor >= 0),

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), optional, must be a 3-letter uppercase code.
  currency            CHAR(3) CHECK (currency ~ '^[A-Z]{3}$'),

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active           BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

### 0018_create_packages.sql

```sql
CREATE TABLE packages (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Stable machine-readable package key.
  -- Definition: CITEXT, required, unique.
  code        CITEXT NOT NULL UNIQUE,

  -- Package name shown in proposals.
  -- Definition: TEXT, required.
  name        TEXT NOT NULL,

  -- Free-text explanation shown to staff.
  -- Definition: TEXT, optional.
  description TEXT,

  -- Package price in minor units.
  -- Definition: BIGINT, required, must satisfy price_minor >= 0.
  price_minor BIGINT NOT NULL CHECK (price_minor >= 0),

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), required, must be a 3-letter uppercase code.
  currency    CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active   BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

### 0019_create_package_services.sql

```sql
CREATE TABLE package_services (
  -- Package that includes the service.
  -- Definition: UUID, required, references packages(id), deleted together with the parent row.
  package_id UUID NOT NULL REFERENCES packages(id) ON DELETE CASCADE,

  -- Service included in the package.
  -- Definition: UUID, required, references services(id).
  service_id UUID NOT NULL REFERENCES services(id),

  -- How many times the service is included.
  -- Definition: INT, required, default 1, must satisfy quantity > 0.
  quantity   INT NOT NULL DEFAULT 1 CHECK (quantity > 0),
  PRIMARY KEY (package_id, service_id)
);
CREATE INDEX idx_package_services_service ON package_services (service_id);
```

### 0020_create_exchange_rates.sql

```sql
CREATE TABLE exchange_rates (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Currency being converted from.
  -- Definition: CHAR(3), required.
  base_currency  CHAR(3) NOT NULL,

  -- Currency being converted to.
  -- Definition: CHAR(3), required.
  quote_currency CHAR(3) NOT NULL,

  -- How many units of the quote currency one unit of the base currency equals.
  -- Definition: NUMERIC(18,8), required, must satisfy rate > 0.
  rate           NUMERIC(18,8) NOT NULL CHECK (rate > 0),

  -- Moment the rate was valid. Rates are recorded when used, never assumed.
  -- Definition: TIMESTAMPTZ, required.
  as_of          TIMESTAMPTZ NOT NULL,

  -- Where the rate came from (provider or manual entry).
  -- Definition: TEXT, optional.
  source         TEXT,
  UNIQUE (base_currency, quote_currency, as_of)
);
CREATE INDEX idx_exchange_rates_pair ON exchange_rates (base_currency, quote_currency, as_of DESC);
```

---

# Marketing and Leads

### 0021_create_events.sql

```sql
CREATE TABLE events (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Branch that owns this record. Used to restrict access per branch.
  -- Definition: UUID, required, references branches(id).
  branch_id  UUID NOT NULL REFERENCES branches(id),

  -- Event name.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- Where the event takes place.
  -- Definition: TEXT, optional.
  venue      TEXT,

  -- When the event starts.
  -- Definition: TIMESTAMPTZ, required.
  starts_at  TIMESTAMPTZ NOT NULL,

  -- When the event ends.
  -- Definition: TIMESTAMPTZ, optional.
  ends_at    TIMESTAMPTZ,

  -- Maximum number of registrations. Empty means no limit.
  -- Definition: INT, optional, must satisfy capacity > 0.
  capacity   INT CHECK (capacity > 0),

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_events_branch_start ON events (branch_id, starts_at DESC, id DESC);
```

### 0022_create_leads.sql

`converted_client_id` gets its foreign key in 0027 (clients).

```sql
CREATE TABLE leads (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                    UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Branch that owns this record. Used to restrict access per branch.
  -- Definition: UUID, required, references branches(id).
  branch_id             UUID NOT NULL REFERENCES branches(id),

  -- Human-friendly unique lead number shown to staff.
  -- Definition: TEXT, required, unique.
  lead_no               TEXT NOT NULL UNIQUE,

  -- Person's given name.
  -- Definition: TEXT, required.
  first_name             TEXT NOT NULL,

  -- Person's middle name. Optional because not everyone has one.
  -- Definition: TEXT, optional.
  middle_name             TEXT,

  -- Person's family name.
  -- Definition: TEXT, required.
  last_name             TEXT NOT NULL,

  -- Lead's email address. Indexed for duplicate detection.
  -- Definition: CITEXT, optional.
  email                 CITEXT,

  -- Contact phone number, ideally in international format.
  -- Definition: TEXT, optional.
  phone                 TEXT,

  -- Country of citizenship.
  -- Definition: UUID, optional, references countries(id).
  nationality_country_id UUID REFERENCES countries(id),

  -- Country where the person currently lives.
  -- Definition: UUID, optional, references countries(id).
  residence_country_id  UUID REFERENCES countries(id),

  -- Language to use when communicating with this person (portal text, templates).
  -- Definition: TEXT, optional.
  preferred_language    TEXT,

  -- IANA time zone name (for example Asia/Manila) used to show times in the person's local time.
  -- Definition: TEXT, optional.
  timezone              TEXT,

  -- How the lead found the company (masterlist).
  -- Definition: UUID, optional, references lead_sources(id).
  source_id             UUID REFERENCES lead_sources(id),

  -- Current stage in the lead pipeline.
  -- Definition: UUID, optional, references stages(id).
  stage_id              UUID REFERENCES stages(id),

  -- Overall lead state: new, contacted, qualified, converted (became a client) or lost.
  -- Definition: TEXT, required, default 'new', allowed values: new, contacted, qualified, converted, lost.
  status                TEXT NOT NULL DEFAULT 'new'
                        CHECK (status IN ('new','contacted','qualified','converted','lost')),

  -- Marks the lead as an FSW lead so it appears in the FSW leads list.
  -- Definition: BOOLEAN, required, default FALSE.
  is_fsw                BOOLEAN NOT NULL DEFAULT FALSE,

  -- Score used for the Top-50 list and rankings. Higher is better.
  -- Definition: INT, required, default 0.
  rank_score            INT NOT NULL DEFAULT 0,          -- drives Top-50 and rankings

  -- Staff member currently responsible for the lead.
  -- Definition: UUID, optional, references staff_users(id).
  assigned_to           UUID REFERENCES staff_users(id),

  -- Client folio created when the lead converted. Empty until conversion.
  -- Definition: UUID, optional.
  converted_client_id   UUID,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by            UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at            TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_leads_branch_page ON leads (branch_id, created_at DESC, id DESC);
CREATE INDEX idx_leads_assignee_status ON leads (assigned_to, status, created_at DESC);
CREATE INDEX idx_leads_stage ON leads (stage_id);
CREATE INDEX idx_leads_source ON leads (source_id);
CREATE INDEX idx_leads_top ON leads (rank_score DESC, id) WHERE status NOT IN ('converted','lost');
CREATE INDEX idx_leads_email ON leads (email);                   -- duplicate detection
CREATE INDEX idx_leads_phone ON leads (phone);                   -- duplicate detection
CREATE INDEX idx_leads_name_trgm ON leads USING gin ((first_name || ' ' || last_name) gin_trgm_ops);
CREATE INDEX idx_leads_last_first ON leads (last_name, first_name);
```

### 0023_create_lead_event_registrations.sql

```sql
CREATE TABLE lead_event_registrations (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Lead that registered.
  -- Definition: UUID, required, references leads(id), deleted together with the parent row.
  lead_id       UUID NOT NULL REFERENCES leads(id) ON DELETE CASCADE,

  -- Event the lead registered for.
  -- Definition: UUID, required, references events(id), deleted together with the parent row.
  event_id      UUID NOT NULL REFERENCES events(id) ON DELETE CASCADE,

  -- When the lead registered.
  -- Definition: TIMESTAMPTZ, required, default now().
  registered_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- Whether the lead actually showed up.
  -- Definition: BOOLEAN, required, default FALSE.
  attended      BOOLEAN NOT NULL DEFAULT FALSE,
  UNIQUE (lead_id, event_id)
);
CREATE INDEX idx_lead_event_reg_event ON lead_event_registrations (event_id);
```

### 0024_create_lead_comments.sql

```sql
CREATE TABLE lead_comments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Lead the comment is about.
  -- Definition: UUID, required, references leads(id), deleted together with the parent row.
  lead_id    UUID NOT NULL REFERENCES leads(id) ON DELETE CASCADE,

  -- Staff member who wrote the comment.
  -- Definition: UUID, required, references staff_users(id).
  author_id  UUID NOT NULL REFERENCES staff_users(id),

  -- Comment text.
  -- Definition: TEXT, required.
  body       TEXT NOT NULL,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_lead_comments_lead ON lead_comments (lead_id, created_at DESC, id DESC);
```

### 0025_create_lead_assignments.sql

Full reassignment history. The current owner is also kept on `leads.assigned_to`.

```sql
CREATE TABLE lead_assignments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Lead that was assigned or reassigned.
  -- Definition: UUID, required, references leads(id), deleted together with the parent row.
  lead_id       UUID NOT NULL REFERENCES leads(id) ON DELETE CASCADE,

  -- Previous owner. Empty for the first assignment.
  -- Definition: UUID, optional, references staff_users(id).
  from_staff_id UUID REFERENCES staff_users(id),

  -- New owner.
  -- Definition: UUID, required, references staff_users(id).
  to_staff_id   UUID NOT NULL REFERENCES staff_users(id),

  -- Why the lead was reassigned.
  -- Definition: TEXT, optional.
  reason        TEXT,

  -- Staff member who made the assignment.
  -- Definition: UUID, required, references staff_users(id).
  assigned_by   UUID NOT NULL REFERENCES staff_users(id),

  -- When the assignment happened. Together the rows form the reassignment history.
  -- Definition: TIMESTAMPTZ, required, default now().
  assigned_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_lead_assignments_lead ON lead_assignments (lead_id, assigned_at DESC);
CREATE INDEX idx_lead_assignments_to ON lead_assignments (to_staff_id, assigned_at DESC);
```

### 0026_create_lead_schedules.sql

```sql
CREATE TABLE lead_schedules (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Lead the appointment is with.
  -- Definition: UUID, required, references leads(id), deleted together with the parent row.
  lead_id    UUID NOT NULL REFERENCES leads(id) ON DELETE CASCADE,

  -- Case officer who holds the appointment. Cannot be double-booked.
  -- Definition: UUID, required, references staff_users(id).
  staff_id   UUID NOT NULL REFERENCES staff_users(id),

  -- Appointment start.
  -- Definition: TIMESTAMPTZ, required.
  starts_at  TIMESTAMPTZ NOT NULL,

  -- Appointment end. Must be after the start.
  -- Definition: TIMESTAMPTZ, required.
  ends_at    TIMESTAMPTZ NOT NULL,

  -- Where the appointment happens (office, online link).
  -- Definition: TEXT, optional.
  location   TEXT,

  -- Appointment state: scheduled, completed, cancelled or no_show.
  -- Definition: TEXT, required, default 'scheduled', allowed values: scheduled, completed, cancelled, no_show.
  status     TEXT NOT NULL DEFAULT 'scheduled'
             CHECK (status IN ('scheduled','completed','cancelled','no_show')),

  -- Extra notes about the appointment.
  -- Definition: TEXT, optional.
  notes      TEXT,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CHECK (ends_at > starts_at),
  -- a case officer cannot be double-booked
  EXCLUDE USING gist (staff_id WITH =, tstzrange(starts_at, ends_at) WITH &&)
    WHERE (status = 'scheduled')
);
CREATE INDEX idx_lead_schedules_lead ON lead_schedules (lead_id);
CREATE INDEX idx_lead_schedules_staff_time ON lead_schedules (staff_id, starts_at);
```

---

# Clients and Documents

### 0027_create_clients.sql

A client is the folio created when a lead converts.

```sql
CREATE TABLE clients (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                      UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Branch that owns this record. Used to restrict access per branch.
  -- Definition: UUID, required, references branches(id).
  branch_id               UUID NOT NULL REFERENCES branches(id),

  -- Human-friendly unique client number (folio number).
  -- Definition: TEXT, required, unique.
  client_no               TEXT NOT NULL UNIQUE,

  -- Lead this client was converted from. Empty if created directly.
  -- Definition: UUID, optional, unique, references leads(id).
  lead_id                 UUID UNIQUE REFERENCES leads(id),

  -- Person's given name.
  -- Definition: TEXT, required.
  first_name               TEXT NOT NULL,

  -- Person's middle name. Optional because not everyone has one.
  -- Definition: TEXT, optional.
  middle_name               TEXT,

  -- Person's family name.
  -- Definition: TEXT, required.
  last_name               TEXT NOT NULL,

  -- Client's email address.
  -- Definition: CITEXT, optional.
  email                   CITEXT,

  -- Contact phone number, ideally in international format.
  -- Definition: TEXT, optional.
  phone                   TEXT,

  -- Date of birth.
  -- Definition: DATE, optional.
  date_of_birth           DATE,

  -- Country of citizenship.
  -- Definition: UUID, optional, references countries(id).
  nationality_country_id  UUID REFERENCES countries(id),

  -- Country where the person currently lives.
  -- Definition: UUID, optional, references countries(id).
  residence_country_id    UUID REFERENCES countries(id),

  -- Country the client plans to move to.
  -- Definition: UUID, optional, references countries(id).
  destination_country_id  UUID REFERENCES countries(id),

  -- Language to use when communicating with this person (portal text, templates).
  -- Definition: TEXT, optional.
  preferred_language      TEXT,

  -- IANA time zone name (for example Asia/Manila) used to show times in the person's local time.
  -- Definition: TEXT, optional.
  timezone                TEXT,

  -- Current stage in the client process.
  -- Definition: UUID, optional, references stages(id).
  stage_id                UUID REFERENCES stages(id),

  -- Overall case state: active, on_hold, completed or closed.
  -- Definition: TEXT, required, default 'active', allowed values: active, on_hold, completed, closed.
  status                  TEXT NOT NULL DEFAULT 'active'
                          CHECK (status IN ('active','on_hold','completed','closed')),

  -- Case officer in charge of the client.
  -- Definition: UUID, optional, references staff_users(id).
  case_officer_id         UUID REFERENCES staff_users(id),

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by              UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_clients_branch_page ON clients (branch_id, created_at DESC, id DESC);
CREATE INDEX idx_clients_case_officer ON clients (case_officer_id, status);
CREATE INDEX idx_clients_stage ON clients (stage_id);
CREATE INDEX idx_clients_destination ON clients (destination_country_id);
CREATE INDEX idx_clients_email ON clients (email);
CREATE INDEX idx_clients_name_trgm ON clients USING gin ((first_name || ' ' || last_name) gin_trgm_ops);
CREATE INDEX idx_clients_last_first ON clients (last_name, first_name);

ALTER TABLE leads
  ADD CONSTRAINT fk_leads_converted_client
  FOREIGN KEY (converted_client_id) REFERENCES clients(id);
CREATE INDEX idx_leads_converted_client ON leads (converted_client_id);
```

### 0028_create_client_applicants.sql

Family members and dependents on one folio.

```sql
CREATE TABLE client_applicants (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                     UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio the applicant belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id              UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Role in the case: principal applicant, spouse, child, parent or other. Only one principal per folio.
  -- Definition: TEXT, required, default 'principal', allowed values: principal, spouse, child, parent, other.
  relationship           TEXT NOT NULL DEFAULT 'principal'
                         CHECK (relationship IN ('principal','spouse','child','parent','other')),

  -- Person's given name.
  -- Definition: TEXT, required.
  first_name              TEXT NOT NULL,

  -- Person's middle name. Optional because not everyone has one.
  -- Definition: TEXT, optional.
  middle_name              TEXT,

  -- Person's family name.
  -- Definition: TEXT, required.
  last_name              TEXT NOT NULL,

  -- Date of birth.
  -- Definition: DATE, optional.
  date_of_birth          DATE,

  -- Country of citizenship.
  -- Definition: UUID, optional, references countries(id).
  nationality_country_id UUID REFERENCES countries(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at             TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at             TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_client_applicants_client ON client_applicants (client_id);
CREATE UNIQUE INDEX uq_client_principal ON client_applicants (client_id) WHERE relationship = 'principal';
```

### 0029_create_client_engagements.sql

```sql
CREATE TABLE client_engagements (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id   UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Staff member who had the interaction.
  -- Definition: UUID, required, references staff_users(id).
  staff_id    UUID NOT NULL REFERENCES staff_users(id),

  -- Type of interaction: call, meeting, email, chat, visit or other.
  -- Definition: TEXT, required, allowed values: call, meeting, email, chat, visit, other.
  kind        TEXT NOT NULL CHECK (kind IN ('call','meeting','email','chat','visit','other')),

  -- What was discussed or agreed.
  -- Definition: TEXT, required.
  summary     TEXT NOT NULL,

  -- When the interaction took place.
  -- Definition: TIMESTAMPTZ, required, default now().
  occurred_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_client_engagements_client ON client_engagements (client_id, occurred_at DESC, id DESC);
CREATE INDEX idx_client_engagements_staff ON client_engagements (staff_id, occurred_at DESC);
```

### 0030_create_client_stage_history.sql

```sql
CREATE TABLE client_stage_history (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id  UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Stage the client moved into.
  -- Definition: UUID, required, references stages(id).
  stage_id   UUID NOT NULL REFERENCES stages(id),

  -- Staff member who moved the client.
  -- Definition: UUID, optional, references staff_users(id).
  changed_by UUID REFERENCES staff_users(id),

  -- Optional explanation of the move.
  -- Definition: TEXT, optional.
  notes      TEXT,

  -- When the stage changed. Rows form the client's progress timeline.
  -- Definition: TIMESTAMPTZ, required, default now().
  changed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_client_stage_history_client ON client_stage_history (client_id, changed_at DESC);
CREATE INDEX idx_client_stage_history_stage ON client_stage_history (stage_id);
```

### 0031_create_client_notes.sql

```sql
CREATE TABLE client_notes (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id     UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Department the author wrote the note for or from.
  -- Definition: UUID, optional, references departments(id).
  department_id UUID REFERENCES departments(id),

  -- Staff member who wrote the note.
  -- Definition: UUID, required, references staff_users(id).
  author_id     UUID NOT NULL REFERENCES staff_users(id),

  -- Note text.
  -- Definition: TEXT, required.
  body          TEXT NOT NULL,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_client_notes_client ON client_notes (client_id, created_at DESC, id DESC);
```

### 0032_create_client_assignments.sql

Assigns clients to admission and processing officers.

```sql
CREATE TABLE client_assignments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id       UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Officer the client is assigned to.
  -- Definition: UUID, required, references staff_users(id).
  staff_id        UUID NOT NULL REFERENCES staff_users(id),

  -- Department of that officer.
  -- Definition: UUID, required, references departments(id).
  department_id   UUID NOT NULL REFERENCES departments(id),

  -- Type of assignment: case_officer, admission or processing. One active assignment per type per client.
  -- Definition: TEXT, required, allowed values: case_officer, admission, processing.
  assignment_role TEXT NOT NULL CHECK (assignment_role IN ('case_officer','admission','processing')),

  -- Staff member who made the assignment.
  -- Definition: UUID, required, references staff_users(id).
  assigned_by     UUID NOT NULL REFERENCES staff_users(id),

  -- When the assignment started.
  -- Definition: TIMESTAMPTZ, required, default now().
  assigned_at     TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the assignment ended. Empty means still active.
  -- Definition: TIMESTAMPTZ, optional.
  unassigned_at   TIMESTAMPTZ
);
CREATE UNIQUE INDEX uq_client_assignments_active
  ON client_assignments (client_id, assignment_role) WHERE unassigned_at IS NULL;
CREATE INDEX idx_client_assignments_staff ON client_assignments (staff_id) WHERE unassigned_at IS NULL;
```

### 0033_create_client_endorsements.sql

The handoff between departments (Sales to Accounting and Documentation).

```sql
CREATE TABLE client_endorsements (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id          UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Department handing the client over (for example Sales).
  -- Definition: UUID, required, references departments(id).
  from_department_id UUID NOT NULL REFERENCES departments(id),

  -- Department receiving the client (for example Accounting or Documentation).
  -- Definition: UUID, required, references departments(id).
  to_department_id   UUID NOT NULL REFERENCES departments(id),

  -- Staff member who sent the endorsement.
  -- Definition: UUID, required, references staff_users(id).
  endorsed_by        UUID NOT NULL REFERENCES staff_users(id),

  -- Handoff state: pending, accepted or returned.
  -- Definition: TEXT, required, default 'pending', allowed values: pending, accepted, returned.
  status             TEXT NOT NULL DEFAULT 'pending'
                     CHECK (status IN ('pending','accepted','returned')),

  -- Message passed along with the handoff.
  -- Definition: TEXT, optional.
  note               TEXT,

  -- When the client was endorsed.
  -- Definition: TIMESTAMPTZ, required, default now().
  endorsed_at        TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- Staff member who accepted or returned the endorsement.
  -- Definition: UUID, optional, references staff_users(id).
  resolved_by        UUID REFERENCES staff_users(id),

  -- When the endorsement was accepted or returned.
  -- Definition: TIMESTAMPTZ, optional.
  resolved_at        TIMESTAMPTZ
);
CREATE INDEX idx_endorsements_inbox ON client_endorsements (to_department_id, status, endorsed_at DESC);
CREATE INDEX idx_endorsements_client ON client_endorsements (client_id);
```

### 0034_create_client_documents.sql

Matches the upload pipeline: compress, encrypt, store on the company server, update the database, notify.

```sql
CREATE TABLE client_documents (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id         UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Family member the document belongs to. Empty means the principal or the whole folio.
  -- Definition: UUID, optional, references client_applicants(id).
  applicant_id      UUID REFERENCES client_applicants(id),

  -- Kind of document (passport, permit, test result).
  -- Definition: UUID, required, references document_types(id).
  document_type_id  UUID NOT NULL REFERENCES document_types(id),

  -- Original name of the uploaded file.
  -- Definition: TEXT, required.
  file_name         TEXT NOT NULL,

  -- Path of the stored file on the company server. The file itself is not kept in the database.
  -- Definition: TEXT, required, unique.
  storage_key       TEXT NOT NULL UNIQUE,         -- path on the company server

  -- File format, for example application/pdf.
  -- Definition: TEXT, optional.
  mime_type         TEXT,

  -- File size in bytes after processing.
  -- Definition: BIGINT, optional, must satisfy size_bytes >= 0.
  size_bytes        BIGINT CHECK (size_bytes >= 0),

  -- SHA-256 fingerprint used to prove the file was not altered or corrupted.
  -- Definition: TEXT, required.
  checksum_sha256   TEXT NOT NULL,

  -- Whether the file was compressed during upload.
  -- Definition: BOOLEAN, required, default FALSE.
  is_compressed     BOOLEAN NOT NULL DEFAULT FALSE,

  -- Whether the stored file is encrypted.
  -- Definition: BOOLEAN, required, default FALSE.
  is_encrypted      BOOLEAN NOT NULL DEFAULT FALSE,

  -- Identifier of the key used to encrypt the file. The key itself is never stored here.
  -- Definition: TEXT, optional.
  encryption_key_id TEXT,

  -- Upload progress: uploading, stored or failed.
  -- Definition: TEXT, required, default 'uploading', allowed values: uploading, stored, failed.
  status            TEXT NOT NULL DEFAULT 'uploading'
                    CHECK (status IN ('uploading','stored','failed')),

  -- Expiry date of the document (passports, permits). Drives reminders.
  -- Definition: DATE, optional.
  expires_on        DATE,

  -- Whether a staff member or a portal user uploaded the file.
  -- Definition: TEXT, required, allowed values: staff, portal.
  uploader_type     TEXT NOT NULL CHECK (uploader_type IN ('staff','portal')),

  -- ID of the uploader in staff_users or portal_users, depending on uploader_type.
  -- Definition: UUID, required.
  uploader_id       UUID NOT NULL,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_client_documents_client ON client_documents (client_id, created_at DESC, id DESC);
CREATE INDEX idx_client_documents_type ON client_documents (document_type_id);
CREATE INDEX idx_client_documents_applicant ON client_documents (applicant_id);
CREATE INDEX idx_client_documents_expiry ON client_documents (expires_on) WHERE expires_on IS NOT NULL;
CREATE INDEX idx_client_documents_status ON client_documents (status) WHERE status <> 'stored';
```

### 0035_create_portal_users.sql

Client logins, fully separate from staff.

```sql
CREATE TABLE portal_users (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this login gives access to. One login per client.
  -- Definition: UUID, required, unique, references clients(id), deleted together with the parent row.
  client_id          UUID NOT NULL UNIQUE REFERENCES clients(id) ON DELETE CASCADE,

  -- Portal login email. Unique and not case sensitive.
  -- Definition: CITEXT, required, unique.
  email              CITEXT NOT NULL UNIQUE,

  -- Hashed password. The plain password is never stored.
  -- Definition: TEXT, required.
  password_hash      TEXT NOT NULL,

  -- Language to use when communicating with this person (portal text, templates).
  -- Definition: TEXT, optional.
  preferred_language TEXT,

  -- Account state: invited, active or suspended.
  -- Definition: TEXT, required, default 'invited', allowed values: invited, active, suspended.
  status             TEXT NOT NULL DEFAULT 'invited'
                     CHECK (status IN ('invited','active','suspended')),

  -- Number of failed logins in a row. Used to lock the account after too many attempts.
  -- Definition: INT, required, default 0.
  failed_login_count INT NOT NULL DEFAULT 0,

  -- If set and in the future, logins are refused until this time.
  -- Definition: TIMESTAMPTZ, optional.
  locked_until       TIMESTAMPTZ,

  -- When the user last logged in successfully.
  -- Definition: TIMESTAMPTZ, optional.
  last_login_at      TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_portal_users_status ON portal_users (status);
```

### 0036_create_portal_sessions.sql

```sql
CREATE TABLE portal_sessions (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Portal user who owns the session.
  -- Definition: UUID, required, references portal_users(id), deleted together with the parent row.
  portal_user_id     UUID NOT NULL REFERENCES portal_users(id) ON DELETE CASCADE,

  -- Hash of the refresh token. Only the hash is stored, never the token itself.
  -- Definition: TEXT, required, unique.
  refresh_token_hash TEXT NOT NULL UNIQUE,

  -- IP address the request came from, kept for security review.
  -- Definition: INET, optional.
  ip_address         INET,

  -- Browser or device identifier sent with the request.
  -- Definition: TEXT, optional.
  user_agent         TEXT,

  -- When the session can no longer be refreshed.
  -- Definition: TIMESTAMPTZ, required.
  expires_at         TIMESTAMPTZ NOT NULL,

  -- When the row was cancelled early. Empty means still valid.
  -- Definition: TIMESTAMPTZ, optional.
  revoked_at         TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_portal_sessions_user ON portal_sessions (portal_user_id) WHERE revoked_at IS NULL;
CREATE INDEX idx_portal_sessions_expiry ON portal_sessions (expires_at);
```

---

# Proposals

`proposals.current_version_id` gets its foreign key in 0039.

### 0037_create_proposal_templates.sql

```sql
CREATE TABLE proposal_templates (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Template name shown in the template library.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- Group used to organize templates.
  -- Definition: TEXT, optional.
  category   TEXT,

  -- Template body as structured JSON (sections, blocks, tables).
  -- Definition: JSONB, required, default '{}'::jsonb.
  content    JSONB NOT NULL DEFAULT '{}'::jsonb,

  -- Template version number.
  -- Definition: INT, required, default 1.
  version_no INT NOT NULL DEFAULT 1,

  -- Hide the template from the library without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active  BOOLEAN NOT NULL DEFAULT TRUE,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_proposal_templates_category ON proposal_templates (category) WHERE is_active;
```

### 0038_create_proposals.sql

```sql
CREATE TABLE proposals (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Human-friendly unique proposal number.
  -- Definition: TEXT, required, unique.
  proposal_no        TEXT NOT NULL UNIQUE,

  -- Client the proposal is for.
  -- Definition: UUID, required, references clients(id).
  client_id          UUID NOT NULL REFERENCES clients(id),

  -- Branch that owns this record. Used to restrict access per branch.
  -- Definition: UUID, required, references branches(id).
  branch_id          UUID NOT NULL REFERENCES branches(id),

  -- Template the proposal started from. Optional.
  -- Definition: UUID, optional, references proposal_templates(id).
  template_id        UUID REFERENCES proposal_templates(id),

  -- Staff member responsible for the proposal.
  -- Definition: UUID, required, references staff_users(id).
  owner_id           UUID NOT NULL REFERENCES staff_users(id),

  -- Proposal state: draft, pending_approval, approved, sent, viewed, negotiation, accepted, rejected or expired.
  -- Definition: TEXT, required, default 'draft', allowed values: draft, pending_approval, approved, sent, viewed, negotiation, accepted, rejected, expired.
  status             TEXT NOT NULL DEFAULT 'draft'
                     CHECK (status IN ('draft','pending_approval','approved','sent','viewed',
                                       'negotiation','accepted','rejected','expired')),

  -- Latest version of the proposal. Older versions are kept untouched.
  -- Definition: UUID, optional.
  current_version_id UUID,

  -- Currency of the proposal total.
  -- Definition: CHAR(3), required, must be a 3-letter uppercase code.
  currency           CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),

  -- Total price of the current version in minor units.
  -- Definition: BIGINT, required, default 0, must satisfy total_minor >= 0.
  total_minor        BIGINT NOT NULL DEFAULT 0 CHECK (total_minor >= 0),

  -- Last day the client can accept the proposal.
  -- Definition: DATE, optional.
  valid_until        DATE,

  -- When the proposal was sent to the client.
  -- Definition: TIMESTAMPTZ, optional.
  sent_at            TIMESTAMPTZ,

  -- When the client accepted the proposal.
  -- Definition: TIMESTAMPTZ, optional.
  accepted_at        TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_proposals_branch_page ON proposals (branch_id, created_at DESC, id DESC);
CREATE INDEX idx_proposals_client ON proposals (client_id, created_at DESC);
CREATE INDEX idx_proposals_owner_status ON proposals (owner_id, status);
CREATE INDEX idx_proposals_expiry ON proposals (valid_until) WHERE status IN ('sent','viewed','negotiation');
```

### 0039_create_proposal_versions.sql

```sql
CREATE TABLE proposal_versions (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal this version belongs to.
  -- Definition: UUID, required, references proposals(id), deleted together with the parent row.
  proposal_id    UUID NOT NULL REFERENCES proposals(id) ON DELETE CASCADE,

  -- Version number, starting at 1 and unique per proposal.
  -- Definition: INT, required.
  version_no     INT NOT NULL,

  -- Full proposal body as structured JSON, exactly as sent.
  -- Definition: JSONB, required, default '{}'::jsonb.
  content        JSONB NOT NULL DEFAULT '{}'::jsonb,

  -- Sum of line items before discounts and tax, in minor units.
  -- Definition: BIGINT, required, default 0.
  subtotal_minor BIGINT NOT NULL DEFAULT 0,

  -- Total discount in minor units.
  -- Definition: BIGINT, required, default 0.
  discount_minor BIGINT NOT NULL DEFAULT 0,

  -- Total tax in minor units.
  -- Definition: BIGINT, required, default 0.
  tax_minor      BIGINT NOT NULL DEFAULT 0,

  -- Final price in minor units.
  -- Definition: BIGINT, required, default 0.
  total_minor    BIGINT NOT NULL DEFAULT 0,

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), required, must be a 3-letter uppercase code.
  currency       CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),

  -- Set when the version is sent. Locked versions can never be edited, only replaced by a new version.
  -- Definition: BOOLEAN, required, default FALSE.
  is_locked      BOOLEAN NOT NULL DEFAULT FALSE,   -- set when sent

  -- Staff member who created this version.
  -- Definition: UUID, required, references staff_users(id).
  created_by     UUID NOT NULL REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (proposal_id, version_no)
);
CREATE INDEX idx_proposal_versions_proposal ON proposal_versions (proposal_id, version_no DESC);

ALTER TABLE proposals
  ADD CONSTRAINT fk_proposals_current_version
  FOREIGN KEY (current_version_id) REFERENCES proposal_versions(id);

CREATE OR REPLACE FUNCTION proposal_versions_block_locked_edit() RETURNS trigger AS $$
BEGIN
  IF OLD.is_locked THEN
    RAISE EXCEPTION 'locked proposal versions are immutable; create a new version';
  END IF;
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_proposal_versions_locked
  BEFORE UPDATE ON proposal_versions
  FOR EACH ROW EXECUTE FUNCTION proposal_versions_block_locked_edit();
```

### 0040_create_proposal_items.sql

```sql
CREATE TABLE proposal_items (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal version the line belongs to.
  -- Definition: UUID, required, references proposal_versions(id), deleted together with the parent row.
  version_id       UUID NOT NULL REFERENCES proposal_versions(id) ON DELETE CASCADE,

  -- Type of line: program, service, package, fee, discount or tax.
  -- Definition: TEXT, required, allowed values: program, service, package, fee, discount, tax.
  kind             TEXT NOT NULL CHECK (kind IN ('program','service','package','fee','discount','tax')),

  -- Study program, when the line is a program.
  -- Definition: UUID, optional, references programs(id).
  program_id       UUID REFERENCES programs(id),

  -- Service, when the line is a service.
  -- Definition: UUID, optional, references services(id).
  service_id       UUID REFERENCES services(id),

  -- Package, when the line is a package.
  -- Definition: UUID, optional, references packages(id).
  package_id       UUID REFERENCES packages(id),

  -- Text shown on the line in the proposal.
  -- Definition: TEXT, required.
  description      TEXT NOT NULL,

  -- How many units are being sold.
  -- Definition: INT, required, default 1, must satisfy quantity > 0.
  quantity         INT NOT NULL DEFAULT 1 CHECK (quantity > 0),

  -- Price of one unit in minor units.
  -- Definition: BIGINT, required.
  unit_price_minor BIGINT NOT NULL,

  -- Discount applied to this line in minor units.
  -- Definition: BIGINT, required, default 0.
  discount_minor   BIGINT NOT NULL DEFAULT 0,

  -- Position used to order rows when displayed. Lower numbers come first.
  -- Definition: INT, required, default 0.
  sort_order       INT NOT NULL DEFAULT 0
);
CREATE INDEX idx_proposal_items_version ON proposal_items (version_id, sort_order);
CREATE INDEX idx_proposal_items_program ON proposal_items (program_id) WHERE program_id IS NOT NULL;
CREATE INDEX idx_proposal_items_service ON proposal_items (service_id) WHERE service_id IS NOT NULL;
```

### 0041_create_proposal_payment_milestones.sql

```sql
CREATE TABLE proposal_payment_milestones (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal version the payment plan belongs to.
  -- Definition: UUID, required, references proposal_versions(id), deleted together with the parent row.
  version_id   UUID NOT NULL REFERENCES proposal_versions(id) ON DELETE CASCADE,

  -- Name of the installment, for example Deposit.
  -- Definition: TEXT, required.
  label        TEXT NOT NULL,

  -- Amount due for this installment in minor units.
  -- Definition: BIGINT, required, must satisfy amount_minor > 0.
  amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),

  -- Date this installment is due.
  -- Definition: DATE, optional.
  due_on       DATE,

  -- Position used to order rows when displayed. Lower numbers come first.
  -- Definition: INT, required, default 0.
  sort_order   INT NOT NULL DEFAULT 0
);
CREATE INDEX idx_proposal_milestones_version ON proposal_payment_milestones (version_id, sort_order);
```

### 0042_create_proposal_approvals.sql

```sql
CREATE TABLE proposal_approvals (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal being approved.
  -- Definition: UUID, required, references proposals(id), deleted together with the parent row.
  proposal_id UUID NOT NULL REFERENCES proposals(id) ON DELETE CASCADE,

  -- Version the approver is reviewing.
  -- Definition: UUID, required, references proposal_versions(id).
  version_id  UUID NOT NULL REFERENCES proposal_versions(id),

  -- Approval level in the chain (1 first). One decision per level per version.
  -- Definition: INT, required, must satisfy level_no > 0.
  level_no    INT NOT NULL CHECK (level_no > 0),

  -- Staff member who must decide.
  -- Definition: UUID, required, references staff_users(id).
  approver_id UUID NOT NULL REFERENCES staff_users(id),

  -- Decision: pending, approved, rejected or revision_requested.
  -- Definition: TEXT, required, default 'pending', allowed values: pending, approved, rejected, revision_requested.
  status      TEXT NOT NULL DEFAULT 'pending'
              CHECK (status IN ('pending','approved','rejected','revision_requested')),

  -- Reason or feedback from the approver.
  -- Definition: TEXT, optional.
  comment     TEXT,

  -- When a decision is due.
  -- Definition: TIMESTAMPTZ, optional.
  deadline_at TIMESTAMPTZ,

  -- When the approver decided.
  -- Definition: TIMESTAMPTZ, optional.
  decided_at  TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (version_id, level_no)
);
CREATE INDEX idx_proposal_approvals_inbox ON proposal_approvals (approver_id, status, deadline_at);
CREATE INDEX idx_proposal_approvals_proposal ON proposal_approvals (proposal_id);
```

### 0043_create_proposal_events.sql

Activity tracking: sent, viewed, downloaded, accepted, and so on.

```sql
CREATE TABLE proposal_events (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal the activity belongs to.
  -- Definition: UUID, required, references proposals(id), deleted together with the parent row.
  proposal_id UUID NOT NULL REFERENCES proposals(id) ON DELETE CASCADE,

  -- Version involved in the activity, if any.
  -- Definition: UUID, optional, references proposal_versions(id).
  version_id  UUID REFERENCES proposal_versions(id),

  -- What happened (sent, viewed, downloaded, accepted, and so on).
  -- Definition: TEXT, required.
  event_type  TEXT NOT NULL,

  -- Who did it: staff, portal (client) or system.
  -- Definition: TEXT, required, allowed values: staff, portal, system.
  actor_type  TEXT NOT NULL CHECK (actor_type IN ('staff','portal','system')),

  -- ID of the staff member or portal user. Empty for system events.
  -- Definition: UUID, optional.
  actor_id    UUID,

  -- Extra details about the event as JSON.
  -- Definition: JSONB, required, default '{}'::jsonb.
  meta        JSONB NOT NULL DEFAULT '{}'::jsonb,

  -- When the event happened.
  -- Definition: TIMESTAMPTZ, required, default now().
  occurred_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_proposal_events_proposal ON proposal_events (proposal_id, occurred_at DESC, id DESC);
```

### 0044_create_proposal_comments.sql

```sql
CREATE TABLE proposal_comments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal being discussed.
  -- Definition: UUID, required, references proposals(id), deleted together with the parent row.
  proposal_id UUID NOT NULL REFERENCES proposals(id) ON DELETE CASCADE,

  -- Version the comment refers to, if any.
  -- Definition: UUID, optional, references proposal_versions(id).
  version_id  UUID REFERENCES proposal_versions(id),

  -- Whether staff or the client wrote the comment.
  -- Definition: TEXT, required, allowed values: staff, portal.
  author_type TEXT NOT NULL CHECK (author_type IN ('staff','portal')),

  -- ID of the author in staff_users or portal_users.
  -- Definition: UUID, required.
  author_id   UUID NOT NULL,

  -- Comment text.
  -- Definition: TEXT, required.
  body        TEXT NOT NULL,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_proposal_comments_proposal ON proposal_comments (proposal_id, created_at DESC, id DESC);
```

---

# Contracts

### 0045_create_contracts.sql

```sql
CREATE TABLE contracts (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Human-friendly unique contract number.
  -- Definition: TEXT, required, unique.
  contract_no        TEXT NOT NULL UNIQUE,

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id).
  client_id          UUID NOT NULL REFERENCES clients(id),

  -- Proposal this contract came from. Optional.
  -- Definition: UUID, optional, references proposals(id).
  proposal_id        UUID REFERENCES proposals(id),

  -- Earlier version or the contract being renewed. Empty for the first one.
  -- Definition: UUID, optional, references contracts(id).
  parent_contract_id UUID REFERENCES contracts(id),     -- previous version or renewal

  -- Contract type: initial_consultation, moa_education, moa_generic or retainer.
  -- Definition: TEXT, required, allowed values: initial_consultation, moa_education, moa_generic, retainer.
  kind               TEXT NOT NULL CHECK (kind IN
                     ('initial_consultation','moa_education','moa_generic','retainer')),

  -- Contract state: draft, sent, signed, active, expired or cancelled.
  -- Definition: TEXT, required, default 'draft', allowed values: draft, sent, signed, active, expired, cancelled.
  status             TEXT NOT NULL DEFAULT 'draft'
                     CHECK (status IN ('draft','sent','signed','active','expired','cancelled')),

  -- Version number. Signed contracts are never edited, a new version is created instead.
  -- Definition: INT, required, default 1.
  version_no         INT NOT NULL DEFAULT 1,

  -- Contract body as structured JSON.
  -- Definition: JSONB, required, default '{}'::jsonb.
  content            JSONB NOT NULL DEFAULT '{}'::jsonb,

  -- Generated PDF of the contract stored as a client document.
  -- Definition: UUID, optional, references client_documents(id).
  document_id        UUID REFERENCES client_documents(id),

  -- Date the contract takes effect.
  -- Definition: DATE, optional.
  starts_on          DATE,

  -- Date the contract ends. Drives renewal alerts.
  -- Definition: DATE, optional.
  expires_on         DATE,

  -- When the contract was fully signed. Once set, the content is locked.
  -- Definition: TIMESTAMPTZ, optional.
  signed_at          TIMESTAMPTZ,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by         UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_contracts_client ON contracts (client_id, created_at DESC);
CREATE INDEX idx_contracts_proposal ON contracts (proposal_id);
CREATE INDEX idx_contracts_status_expiry ON contracts (status, expires_on);
CREATE INDEX idx_contracts_kind ON contracts (kind, created_at DESC, id DESC);

CREATE OR REPLACE FUNCTION contracts_block_signed_edit() RETURNS trigger AS $$
BEGIN
  IF OLD.signed_at IS NOT NULL
     AND (NEW.content IS DISTINCT FROM OLD.content
          OR NEW.client_id IS DISTINCT FROM OLD.client_id
          OR NEW.kind IS DISTINCT FROM OLD.kind) THEN
    RAISE EXCEPTION 'signed contracts are immutable; create a new version';
  END IF;
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_contracts_signed
  BEFORE UPDATE ON contracts
  FOR EACH ROW EXECUTE FUNCTION contracts_block_signed_edit();
```

### 0046_create_contract_signatures.sql

```sql
CREATE TABLE contract_signatures (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Contract that was signed.
  -- Definition: UUID, required, references contracts(id), deleted together with the parent row.
  contract_id   UUID NOT NULL REFERENCES contracts(id) ON DELETE CASCADE,

  -- Whether staff or the client signed.
  -- Definition: TEXT, required, allowed values: staff, portal.
  signer_type   TEXT NOT NULL CHECK (signer_type IN ('staff','portal')),

  -- ID of the signer in staff_users or portal_users.
  -- Definition: UUID, required.
  signer_id     UUID NOT NULL,

  -- When the signature was made.
  -- Definition: TIMESTAMPTZ, required, default now().
  signed_at     TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- IP address the request came from, kept for security review.
  -- Definition: INET, optional.
  ip_address    INET,

  -- Browser or device identifier sent with the request.
  -- Definition: TEXT, optional.
  user_agent    TEXT,

  -- Hash of the exact content that was signed. Proves what the signer saw.
  -- Definition: TEXT, required.
  evidence_hash TEXT NOT NULL,        -- hash of the exact signed content
  UNIQUE (contract_id, signer_type, signer_id)
);
CREATE INDEX idx_contract_signatures_contract ON contract_signatures (contract_id);
```

---

# Finance

### 0047_create_invoices.sql

```sql
CREATE TABLE invoices (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Human-friendly unique invoice number.
  -- Definition: TEXT, required, unique.
  invoice_no   TEXT NOT NULL UNIQUE,

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id).
  client_id    UUID NOT NULL REFERENCES clients(id),

  -- Accepted proposal this invoice was generated from.
  -- Definition: UUID, optional, references proposals(id).
  proposal_id  UUID REFERENCES proposals(id),

  -- Contract this invoice relates to.
  -- Definition: UUID, optional, references contracts(id).
  contract_id  UUID REFERENCES contracts(id),

  -- Invoice state: draft, issued, partially_paid, paid or void.
  -- Definition: TEXT, required, default 'draft', allowed values: draft, issued, partially_paid, paid, void.
  status       TEXT NOT NULL DEFAULT 'draft'
               CHECK (status IN ('draft','issued','partially_paid','paid','void')),

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), required, must be a 3-letter uppercase code.
  currency     CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),

  -- Invoice total in minor units.
  -- Definition: BIGINT, required, must satisfy total_minor >= 0.
  total_minor  BIGINT NOT NULL CHECK (total_minor >= 0),

  -- Date the invoice was issued.
  -- Definition: DATE, optional.
  issued_on    DATE,

  -- Date payment is due. Drives reminders.
  -- Definition: DATE, optional.
  due_on       DATE,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by   UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_invoices_client ON invoices (client_id, created_at DESC);
CREATE INDEX idx_invoices_status_due ON invoices (status, due_on);
CREATE INDEX idx_invoices_proposal ON invoices (proposal_id);
CREATE INDEX idx_invoices_page ON invoices (created_at DESC, id DESC);
```

### 0048_create_invoice_items.sql

```sql
CREATE TABLE invoice_items (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Invoice the line belongs to.
  -- Definition: UUID, required, references invoices(id), deleted together with the parent row.
  invoice_id       UUID NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,

  -- Text shown on the line.
  -- Definition: TEXT, required.
  description      TEXT NOT NULL,

  -- How many units are billed.
  -- Definition: INT, required, default 1, must satisfy quantity > 0.
  quantity         INT NOT NULL DEFAULT 1 CHECK (quantity > 0),

  -- Price of one unit in minor units.
  -- Definition: BIGINT, required.
  unit_price_minor BIGINT NOT NULL,

  -- Position used to order rows when displayed. Lower numbers come first.
  -- Definition: INT, required, default 0.
  sort_order       INT NOT NULL DEFAULT 0
);
CREATE INDEX idx_invoice_items_invoice ON invoice_items (invoice_id, sort_order);
```

### 0049_create_payments.sql

```sql
CREATE TABLE payments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                       UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Human-friendly unique payment number.
  -- Definition: TEXT, required, unique.
  payment_no               TEXT NOT NULL UNIQUE,

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id).
  client_id                UUID NOT NULL REFERENCES clients(id),

  -- Invoice this payment settles. Optional.
  -- Definition: UUID, optional, references invoices(id).
  invoice_id               UUID REFERENCES invoices(id),

  -- Proposal this payment is for. Optional.
  -- Definition: UUID, optional, references proposals(id).
  proposal_id              UUID REFERENCES proposals(id),

  -- How it was paid: stripe, bank_transfer, cash, e_wallet or other.
  -- Definition: TEXT, required, allowed values: stripe, bank_transfer, cash, e_wallet, other.
  method                   TEXT NOT NULL
                           CHECK (method IN ('stripe','bank_transfer','cash','e_wallet','other')),

  -- Payment state: pending, succeeded, failed, refunded or partially_refunded.
  -- Definition: TEXT, required, default 'pending', allowed values: pending, succeeded, failed, refunded, partially_refunded.
  status                   TEXT NOT NULL DEFAULT 'pending'
                           CHECK (status IN ('pending','succeeded','failed','refunded','partially_refunded')),

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), required, must be a 3-letter uppercase code.
  currency                 CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),

  -- Amount paid in minor units. Must be above zero.
  -- Definition: BIGINT, required, must satisfy amount_minor > 0.
  amount_minor             BIGINT NOT NULL CHECK (amount_minor > 0),

  -- Rate used if the amount was converted. Empty when no conversion happened.
  -- Definition: NUMERIC(18,8), optional.
  exchange_rate            NUMERIC(18,8),            -- recorded only when a conversion was used

  -- Stripe payment ID for card payments. Used to match Stripe webhooks.
  -- Definition: TEXT, optional, unique.
  stripe_payment_intent_id TEXT UNIQUE,

  -- Bank or receipt reference typed in by staff.
  -- Definition: TEXT, optional.
  reference_no             TEXT,

  -- When the money was received.
  -- Definition: TIMESTAMPTZ, optional.
  received_at              TIMESTAMPTZ,

  -- Staff member who recorded a manual payment.
  -- Definition: UUID, optional, references staff_users(id).
  recorded_by              UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at               TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at               TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_payments_client ON payments (client_id, received_at DESC);
CREATE INDEX idx_payments_invoice ON payments (invoice_id);
CREATE INDEX idx_payments_proposal ON payments (proposal_id);
CREATE INDEX idx_payments_status ON payments (status, created_at DESC);
CREATE INDEX idx_payments_page ON payments (created_at DESC, id DESC);
```

### 0050_create_refunds.sql

```sql
CREATE TABLE refunds (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Payment being refunded.
  -- Definition: UUID, required, references payments(id).
  payment_id       UUID NOT NULL REFERENCES payments(id),

  -- Amount refunded in minor units.
  -- Definition: BIGINT, required, must satisfy amount_minor > 0.
  amount_minor     BIGINT NOT NULL CHECK (amount_minor > 0),

  -- Why the refund was made.
  -- Definition: TEXT, optional.
  reason           TEXT,

  -- Refund state: pending, succeeded or failed.
  -- Definition: TEXT, required, default 'pending', allowed values: pending, succeeded, failed.
  status           TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','succeeded','failed')),

  -- Stripe refund ID for card refunds.
  -- Definition: TEXT, optional, unique.
  stripe_refund_id TEXT UNIQUE,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by       UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_refunds_payment ON refunds (payment_id);
```

### 0051_create_stripe_webhook_events.sql

Keeps webhook processing idempotent.

```sql
CREATE TABLE stripe_webhook_events (
  -- Stripe's own event ID. Using it as the key makes webhook handling idempotent (a repeated event is ignored).
  -- Definition: TEXT, required, primary key.
  id           TEXT PRIMARY KEY,               -- Stripe event id

  -- Stripe event name, for example payment_intent.succeeded.
  -- Definition: TEXT, required.
  event_type   TEXT NOT NULL,

  -- Raw event body from Stripe.
  -- Definition: JSONB, required.
  payload      JSONB NOT NULL,

  -- When the webhook arrived.
  -- Definition: TIMESTAMPTZ, required, default now().
  received_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the event was handled. Empty means still waiting.
  -- Definition: TIMESTAMPTZ, optional.
  processed_at TIMESTAMPTZ
);
CREATE INDEX idx_stripe_events_unprocessed ON stripe_webhook_events (received_at) WHERE processed_at IS NULL;
```

---

# Messaging

### 0052_create_channel_consents.sql

```sql
CREATE TABLE channel_consents (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Whether the person is a lead or a client.
  -- Definition: TEXT, required, allowed values: lead, client.
  subject_type TEXT NOT NULL CHECK (subject_type IN ('lead','client')),

  -- ID of the lead or client.
  -- Definition: UUID, required.
  subject_id   UUID NOT NULL,

  -- Messaging channel the consent applies to.
  -- Definition: TEXT, required, allowed values: whatsapp, messenger, instagram, email, sms, other.
  channel      TEXT NOT NULL CHECK (channel IN ('whatsapp','messenger','instagram','email','sms','other')),

  -- opted_in (may be contacted) or opted_out (must not be contacted).
  -- Definition: TEXT, required, allowed values: opted_in, opted_out.
  status       TEXT NOT NULL CHECK (status IN ('opted_in','opted_out')),

  -- How consent was given or withdrawn (form, reply STOP, staff entry).
  -- Definition: TEXT, optional.
  source       TEXT,

  -- When the consent decision was recorded.
  -- Definition: TIMESTAMPTZ, required, default now().
  recorded_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (subject_type, subject_id, channel)
);
```

### 0053_create_conversations.sql

```sql
CREATE TABLE conversations (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Branch that owns this record. Used to restrict access per branch.
  -- Definition: UUID, required, references branches(id).
  branch_id       UUID NOT NULL REFERENCES branches(id),

  -- Whether the conversation is with a lead or a client.
  -- Definition: TEXT, required, allowed values: lead, client.
  subject_type    TEXT NOT NULL CHECK (subject_type IN ('lead','client')),

  -- ID of the lead or client.
  -- Definition: UUID, required.
  subject_id      UUID NOT NULL,

  -- Messaging channel: whatsapp, messenger, instagram, email, sms or other.
  -- Definition: TEXT, required, allowed values: whatsapp, messenger, instagram, email, sms, other.
  channel         TEXT NOT NULL CHECK (channel IN ('whatsapp','messenger','instagram','email','sms','other')),

  -- Conversation or contact ID at the channel provider. Used to match incoming messages.
  -- Definition: TEXT, optional.
  external_id     TEXT,

  -- Officer handling the conversation in the unified inbox.
  -- Definition: UUID, optional, references staff_users(id).
  assigned_to     UUID REFERENCES staff_users(id),

  -- open or closed.
  -- Definition: TEXT, required, default 'open', allowed values: open, closed.
  status          TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','closed')),

  -- Time of the newest message. Used to sort the inbox.
  -- Definition: TIMESTAMPTZ, optional.
  last_message_at TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (channel, external_id)
);
CREATE INDEX idx_conversations_inbox ON conversations (assigned_to, status, last_message_at DESC);
CREATE INDEX idx_conversations_subject ON conversations (subject_type, subject_id);
CREATE INDEX idx_conversations_branch ON conversations (branch_id, last_message_at DESC, id DESC);
```

### 0054_create_message_templates.sql

```sql
CREATE TABLE message_templates (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Template name shown to staff.
  -- Definition: TEXT, required.
  name                 TEXT NOT NULL,

  -- Channel the template is for.
  -- Definition: TEXT, required.
  channel              TEXT NOT NULL,

  -- Message text. Supports {{variables}} filled in per recipient.
  -- Definition: TEXT, required.
  body                 TEXT NOT NULL,              -- supports {{variables}}

  -- ID of the template approved by the provider (needed for WhatsApp outside the 24-hour window).
  -- Definition: TEXT, optional.
  provider_template_id TEXT,                       -- approved WhatsApp template

  -- Provider approval state: draft, pending, approved or rejected.
  -- Definition: TEXT, required, default 'draft', allowed values: draft, pending, approved, rejected.
  approval_status      TEXT NOT NULL DEFAULT 'draft'
                       CHECK (approval_status IN ('draft','pending','approved','rejected')),

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active            BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (channel, name)
);
```

### 0055_create_messages.sql

```sql
CREATE TABLE messages (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Conversation the message belongs to.
  -- Definition: UUID, required, references conversations(id), deleted together with the parent row.
  conversation_id     UUID NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,

  -- inbound (from the person) or outbound (from staff).
  -- Definition: TEXT, required, allowed values: inbound, outbound.
  direction           TEXT NOT NULL CHECK (direction IN ('inbound','outbound')),

  -- Message text. Never written to logs.
  -- Definition: TEXT, optional.
  body                TEXT,

  -- Template used to send the message, if any.
  -- Definition: UUID, optional, references message_templates(id).
  template_id         UUID REFERENCES message_templates(id),

  -- List of attached files as JSON.
  -- Definition: JSONB, required, default '[]'::jsonb.
  attachments         JSONB NOT NULL DEFAULT '[]'::jsonb,

  -- Delivery state: queued, sent, delivered, read, failed or received.
  -- Definition: TEXT, required, default 'queued', allowed values: queued, sent, delivered, read, failed, received.
  status              TEXT NOT NULL DEFAULT 'queued'
                      CHECK (status IN ('queued','sent','delivered','read','failed','received')),

  -- Message ID at the provider. Prevents duplicate processing of the same webhook.
  -- Definition: TEXT, optional.
  external_message_id TEXT,

  -- Staff member who sent an outbound message.
  -- Definition: UUID, optional, references staff_users(id).
  sent_by             UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (conversation_id, external_message_id)    -- idempotent inbound webhooks
);
CREATE INDEX idx_messages_conversation ON messages (conversation_id, created_at DESC, id DESC);
CREATE INDEX idx_messages_queue ON messages (created_at) WHERE status = 'queued';
```

---

# Calendar and Tasks

### 0056_create_calendar_events.sql

```sql
CREATE TABLE calendar_events (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Staff member whose calendar holds the event.
  -- Definition: UUID, required, references staff_users(id).
  owner_id     UUID NOT NULL REFERENCES staff_users(id),

  -- Type of entry: meeting, reminder, deadline or follow_up.
  -- Definition: TEXT, required, allowed values: meeting, reminder, deadline, follow_up.
  kind         TEXT NOT NULL CHECK (kind IN ('meeting','reminder','deadline','follow_up')),

  -- Event title.
  -- Definition: TEXT, required.
  title        TEXT NOT NULL,

  -- Event start.
  -- Definition: TIMESTAMPTZ, required.
  starts_at    TIMESTAMPTZ NOT NULL,

  -- Event end. Empty for reminders.
  -- Definition: TIMESTAMPTZ, optional.
  ends_at      TIMESTAMPTZ,

  -- IANA time zone name (for example Asia/Manila) used to show times in the person's local time.
  -- Definition: TEXT, required, default 'Asia/Manila'.
  timezone     TEXT NOT NULL DEFAULT 'Asia/Manila',

  -- Repeat rule in iCalendar format for recurring events.
  -- Definition: TEXT, optional.
  rrule        TEXT,                                -- recurring events

  -- Kind of record the event is about (lead, client, proposal, contract, invoice, document).
  -- Definition: TEXT, optional.
  related_type TEXT,                                -- lead, client, proposal, contract, invoice, document

  -- ID of that record.
  -- Definition: UUID, optional.
  related_id   UUID,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_calendar_owner_time ON calendar_events (owner_id, starts_at);
CREATE INDEX idx_calendar_related ON calendar_events (related_type, related_id);
```

### 0057_create_tasks.sql

```sql
CREATE TABLE tasks (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Short task name.
  -- Definition: TEXT, required.
  title        TEXT NOT NULL,

  -- Free-text explanation shown to staff.
  -- Definition: TEXT, optional.
  description  TEXT,

  -- Staff member who must do the task.
  -- Definition: UUID, optional, references staff_users(id).
  assignee_id  UUID REFERENCES staff_users(id),

  -- Kind of record the task is about (lead, client, proposal).
  -- Definition: TEXT, optional.
  related_type TEXT,

  -- ID of that record.
  -- Definition: UUID, optional.
  related_id   UUID,

  -- Task state: open, in_progress, done or cancelled.
  -- Definition: TEXT, required, default 'open', allowed values: open, in_progress, done, cancelled.
  status       TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','in_progress','done','cancelled')),

  -- Urgency: low, normal, high or urgent.
  -- Definition: TEXT, required, default 'normal', allowed values: low, normal, high, urgent.
  priority     TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('low','normal','high','urgent')),

  -- Deadline for the task.
  -- Definition: TIMESTAMPTZ, optional.
  due_at       TIMESTAMPTZ,

  -- When the task was finished.
  -- Definition: TIMESTAMPTZ, optional.
  completed_at TIMESTAMPTZ,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by   UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_tasks_assignee ON tasks (assignee_id, status, due_at);
CREATE INDEX idx_tasks_related ON tasks (related_type, related_id);
```

---

# Platform

### 0058_create_notifications.sql

```sql
CREATE TABLE notifications (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Whether the notification goes to staff or a portal user.
  -- Definition: TEXT, required, allowed values: staff, portal.
  recipient_type TEXT NOT NULL CHECK (recipient_type IN ('staff','portal')),

  -- ID of the staff member or portal user.
  -- Definition: UUID, required.
  recipient_id   UUID NOT NULL,

  -- Notification category used for icons and filtering.
  -- Definition: TEXT, required.
  kind           TEXT NOT NULL,

  -- Short headline.
  -- Definition: TEXT, required.
  title          TEXT NOT NULL,

  -- Longer message text.
  -- Definition: TEXT, optional.
  body           TEXT,

  -- Where the notification takes the user when clicked.
  -- Definition: TEXT, optional.
  link           TEXT,

  -- When it was read. Empty means unread.
  -- Definition: TIMESTAMPTZ, optional.
  read_at        TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_notifications_recipient ON notifications (recipient_type, recipient_id, created_at DESC, id DESC);
CREATE INDEX idx_notifications_unread ON notifications (recipient_type, recipient_id) WHERE read_at IS NULL;
```

### 0059_create_jobs.sql

PostgreSQL-backed queue. Workers claim rows with `FOR UPDATE SKIP LOCKED`.

```sql
CREATE TABLE jobs (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Named queue so different workers can handle different jobs.
  -- Definition: TEXT, required, default 'default'.
  queue        TEXT NOT NULL DEFAULT 'default',

  -- Type of job: send_email, send_sms, send_message, generate_pdf, remind, backup.
  -- Definition: TEXT, required.
  kind         TEXT NOT NULL,           -- send_email, send_sms, send_message, generate_pdf, remind, backup

  -- Job input data as JSON.
  -- Definition: JSONB, required, default '{}'::jsonb.
  payload      JSONB NOT NULL DEFAULT '{}'::jsonb,

  -- Job state: queued, running, succeeded, failed or dead (gave up).
  -- Definition: TEXT, required, default 'queued', allowed values: queued, running, succeeded, failed, dead.
  status       TEXT NOT NULL DEFAULT 'queued'
               CHECK (status IN ('queued','running','succeeded','failed','dead')),

  -- Earliest time the job may run. Used for scheduled reminders and retries.
  -- Definition: TIMESTAMPTZ, required, default now().
  run_at       TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- How many times the job has been tried.
  -- Definition: INT, required, default 0.
  attempts     INT NOT NULL DEFAULT 0,

  -- Attempts allowed before the job is marked dead.
  -- Definition: INT, required, default 5.
  max_attempts INT NOT NULL DEFAULT 5,

  -- When a worker claimed the job.
  -- Definition: TIMESTAMPTZ, optional.
  locked_at    TIMESTAMPTZ,

  -- Name of the worker that claimed the job.
  -- Definition: TEXT, optional.
  locked_by    TEXT,

  -- Error message from the latest failed attempt.
  -- Definition: TEXT, optional.
  last_error   TEXT,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_jobs_ready ON jobs (queue, run_at) WHERE status = 'queued';
CREATE INDEX idx_jobs_stuck ON jobs (locked_at) WHERE status = 'running';
CREATE INDEX idx_jobs_failed ON jobs (created_at DESC) WHERE status IN ('failed','dead');
```

### 0060_create_audit_logs.sql

Who viewed, changed, downloaded or exported what. Append-only.

```sql
CREATE TABLE audit_logs (
  -- Unique ID of the row, generated automatically.
  -- Definition: BIGINT, auto-increment, required, primary key.
  id          BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

  -- Who did it: staff, portal (client) or system.
  -- Definition: TEXT, required, allowed values: staff, portal, system.
  actor_type  TEXT NOT NULL CHECK (actor_type IN ('staff','portal','system')),

  -- ID of the staff member or portal user. Empty for system actions.
  -- Definition: UUID, optional.
  actor_id    UUID,

  -- What was done: view, create, update, download, export, login and so on.
  -- Definition: TEXT, required.
  action      TEXT NOT NULL,            -- view, create, update, download, export, login, ...

  -- Kind of record that was touched (client, document, payment).
  -- Definition: TEXT, required.
  entity_type TEXT NOT NULL,

  -- ID of the record that was touched.
  -- Definition: UUID, optional.
  entity_id   UUID,

  -- Branch of the record, for per-branch audit review.
  -- Definition: UUID, optional, references branches(id).
  branch_id   UUID REFERENCES branches(id),

  -- IP address the request came from, kept for security review.
  -- Definition: INET, optional.
  ip_address  INET,

  -- Extra details as JSON. Never contains document contents or message bodies.
  -- Definition: JSONB, required, default '{}'::jsonb.
  meta        JSONB NOT NULL DEFAULT '{}'::jsonb,   -- never document contents or message bodies

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_audit_entity ON audit_logs (entity_type, entity_id, created_at DESC);
CREATE INDEX idx_audit_actor ON audit_logs (actor_type, actor_id, created_at DESC);
CREATE INDEX idx_audit_created_brin ON audit_logs USING brin (created_at);
```

### 0061_create_error_reports.sql

Every error is recorded, then reported by email (detailed) and SMS (alert).

```sql
CREATE TABLE error_reports (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Where the error came from: backend, frontend, worker or provider.
  -- Definition: TEXT, required, allowed values: backend, frontend, worker, provider.
  source           TEXT NOT NULL CHECK (source IN ('backend','frontend','worker','provider')),

  -- warning, error or critical. Decides whether an SMS alert is sent.
  -- Definition: TEXT, required, default 'error', allowed values: warning, error, critical.
  severity         TEXT NOT NULL DEFAULT 'error' CHECK (severity IN ('warning','error','critical')),

  -- HTTP status code, if the error came from a request.
  -- Definition: INT, optional.
  status_code      INT,

  -- Request path where the error happened.
  -- Definition: TEXT, optional.
  route            TEXT,

  -- ID that ties the error to the request logs.
  -- Definition: TEXT, optional.
  request_id       TEXT,

  -- Short error message.
  -- Definition: TEXT, required.
  message          TEXT NOT NULL,

  -- Technical detail such as a stack trace. Must not contain secrets or personal data.
  -- Definition: TEXT, optional.
  detail           TEXT,                          -- stack trace, no secrets or personal data

  -- When the detailed email report was sent.
  -- Definition: TIMESTAMPTZ, optional.
  email_sent_at    TIMESTAMPTZ,

  -- When the SMS alert was sent.
  -- Definition: TIMESTAMPTZ, optional.
  sms_sent_at      TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_error_reports_created ON error_reports (created_at DESC, id DESC);
CREATE INDEX idx_error_reports_severity ON error_reports (severity, created_at DESC);
CREATE INDEX idx_error_reports_unsent ON error_reports (created_at)
  WHERE email_sent_at IS NULL OR sms_sent_at IS NULL;
```

### 0062_create_system_metrics.sql

Feeds the system performance dashboard.

```sql
CREATE TABLE system_metrics (
  -- Unique ID of the row, generated automatically.
  -- Definition: BIGINT, auto-increment, required, primary key.
  id                  BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

  -- When the snapshot was taken.
  -- Definition: TIMESTAMPTZ, required, default now().
  captured_at         TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- Requests handled per second.
  -- Definition: NUMERIC(10,2), required.
  requests_per_second NUMERIC(10,2) NOT NULL,

  -- Requests waiting in the queue.
  -- Definition: INT, required.
  queued_requests     INT NOT NULL,

  -- Requests currently being processed.
  -- Definition: INT, required.
  pending_requests    INT NOT NULL,

  -- Percentage of requests that failed.
  -- Definition: NUMERIC(5,2), required.
  error_rate          NUMERIC(5,2) NOT NULL,       -- percent

  -- Percentage of requests that succeeded.
  -- Definition: NUMERIC(5,2), required.
  success_rate        NUMERIC(5,2) NOT NULL        -- percent
);
CREATE INDEX idx_system_metrics_time ON system_metrics (captured_at DESC);
```

---

# Archive and Triggers

### 0063_create_archive_records.sql

Deleted rows land here, so recovery is a copy back.

```sql
CREATE TABLE archive_records (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Table the deleted row came from.
  -- Definition: TEXT, required.
  source_table TEXT NOT NULL,

  -- ID the row had in its source table.
  -- Definition: UUID, required.
  source_id    UUID NOT NULL,

  -- Complete copy of the deleted row as JSON, ready to restore.
  -- Definition: JSONB, required.
  payload      JSONB NOT NULL,

  -- Staff member who deleted the row, taken from the app.current_user_id setting.
  -- Definition: UUID, optional.
  deleted_by   UUID,                                -- from the app.current_user_id session setting

  -- When the row was deleted.
  -- Definition: TIMESTAMPTZ, required, default now().
  deleted_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_archive_source ON archive_records (source_table, source_id);
CREATE INDEX idx_archive_deleted_at ON archive_records (deleted_at DESC);

CREATE OR REPLACE FUNCTION archive_on_delete() RETURNS trigger AS $$
BEGIN
  INSERT INTO archive_records (source_table, source_id, payload, deleted_by)
  VALUES (TG_TABLE_NAME, OLD.id, to_jsonb(OLD),
          NULLIF(current_setting('app.current_user_id', true), '')::uuid);
  RETURN OLD;
END;
$$ LANGUAGE plpgsql;
```

The API sets `SET LOCAL app.current_user_id = '<uuid>'` at the start of each transaction so the archive knows who deleted the row.

### 0064_attach_archive_triggers.sql

```sql
DO $$
DECLARE t TEXT;
BEGIN
  FOREACH t IN ARRAY ARRAY[
    'staff_users','leads','lead_comments','lead_schedules','events',
    'clients','client_applicants','client_notes','client_documents',
    'proposal_templates','proposals','contracts','invoices','payments',
    'conversations','messages','message_templates','tasks','calendar_events',
    'schools','programs','services','packages','document_types','stages','lead_sources'
  ] LOOP
    EXECUTE format(
      'CREATE TRIGGER trg_%1$s_archive BEFORE DELETE ON %1$I
       FOR EACH ROW EXECUTE FUNCTION archive_on_delete()', t);
  END LOOP;
END $$;
```

### 0065_attach_updated_at_triggers.sql

```sql
DO $$
DECLARE t TEXT;
BEGIN
  FOREACH t IN ARRAY ARRAY[
    'branches','departments','roles','staff_users','document_types','stages',
    'schools','programs','lead_sources','services','packages','events','leads',
    'clients','client_applicants','client_documents','portal_users',
    'proposal_templates','proposals','contracts','invoices','payments',
    'conversations','message_templates','tasks','calendar_events'
  ] LOOP
    EXECUTE format(
      'CREATE TRIGGER trg_%1$s_updated BEFORE UPDATE ON %1$I
       FOR EACH ROW EXECUTE FUNCTION set_updated_at()', t);
  END LOOP;
END $$;
```

### 0066_create_partner_institutions.sql

```sql
CREATE TABLE partner_institutions (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Partner kind: a school a student can apply to, or a company a worker can join.
  -- Definition: TEXT, required, allowed values: school, company.
  kind       TEXT NOT NULL CHECK (kind IN ('school', 'company')),

  -- Partner name shown to marketing when pitching leads.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- Country where the partner is.
  -- Definition: UUID, optional, references countries(id).
  country_id UUID REFERENCES countries(id),

  -- City where the partner is.
  -- Definition: TEXT, optional.
  city       TEXT,

  -- Partner website address.
  -- Definition: TEXT, optional.
  website    TEXT,

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active  BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_partner_institutions_kind_country ON partner_institutions (kind, country_id);
CREATE INDEX idx_partner_institutions_name_trgm ON partner_institutions USING gin (name gin_trgm_ops);

CREATE TRIGGER trg_partner_institutions_archive
  BEFORE DELETE ON partner_institutions
  FOR EACH ROW EXECUTE FUNCTION archive_on_delete();

CREATE TRIGGER trg_partner_institutions_updated
  BEFORE UPDATE ON partner_institutions
  FOR EACH ROW EXECUTE FUNCTION set_updated_at();
```

---

## Notes

- **Seeding:** `seeder.rs` should insert in file order: roles, permissions and role_permissions, departments, branches, countries, document types, stages, lead sources, then sample data.
- **Backups:** the 3-hourly backup is an infrastructure job (`pg_dump` or WAL archiving), not a table. The `jobs` table only schedules it.
- **Later scaling:** if `audit_logs` or `messages` grow very large, partition them by month. This is deferred until measured slowness appears.
- **Open points:** family members on one folio (0028) and the e-signature standard (0046) are still to be confirmed in discovery.
