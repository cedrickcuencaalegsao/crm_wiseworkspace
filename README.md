<p align="center">
  <img src="./frontend/assets/images/company_logo_blue.png" alt="WISE Immigration and Study Services" width="360">
</p>

<h1 align="center">Wise Workspace</h1>

<p align="center">
  The CRM for <strong>WISE Immigration and Study Services</strong>.<br>
  <em>"Think Visa. Think Wise."</em>
</p>

---

## 👋 Hello, contributor

**Wise Workspace is the internal CRM of WISE Immigration and Study Services**, a visa processing and
immigration consulting firm. Staff use it to manage leads, clients, proposals, contracts, documents,
payments, and day-to-day work for people applying for visas and studying abroad.

Before you start, please keep in mind:

- **This system handles real client data** (passports, visa applications, personal and financial details).
  Never commit secrets, real client data, database dumps, or `config.toml`.
- Use fake or sample data when testing, and keep screenshots free of real client information.
- When in doubt about anything touching client data or access control, ask before merging.

## 📋 Features

The full list of features, grouped by user type (Client, Marketing, Sales, Finance, Documentation, Admin and Dev),
is in **[features.md](features.md)**.

Each feature there shows the status of its migrations, frontend and backend, and its overall status:
Implemented, Partial or Not implemented.

[Open the feature list](features.md)

## 🧰 Tech stack

| Part           | Tech |
|----------------|------|
| Language       | [Rust](https://www.rust-lang.org) (edition 2021), organized as a Cargo workspace |
| Backend        | Rust, [axum](https://github.com/tokio-rs/axum) 0.8 (REST and WebSocket), [Tokio](https://tokio.rs) 1, [sqlx](https://github.com/launchbadge/sqlx) 0.9.1 (PostgreSQL and migrations), [Redis](https://redis.io) |
| API            | REST, GraphQL with [async-graphql](https://github.com/async-graphql/async-graphql) 7, server-sent events and WebSocket notifications |
| Authentication | [argon2](https://github.com/RustCrypto/password-hashes) password hashing, [jsonwebtoken](https://github.com/Keats/jsonwebtoken) 9 |
| Logging        | [tracing](https://github.com/tokio-rs/tracing) with JSON output, [tower-http](https://github.com/tower-rs/tower-http) request IDs |
| Database       | [PostgreSQL](https://www.postgresql.org) 18 |
| Cache          | [Redis](https://redis.io) 8 |
| Frontend       | Rust, [Dioxus](https://dioxuslabs.com) **0.7.9** (web + router) compiled to WebAssembly, [reqwest](https://github.com/seanmonstar/reqwest) for API calls, pure CSS, [Lucide](https://lucide.dev) icons, Inter font (self-hosted) |
| Spreadsheets   | [calamine](https://github.com/tafia/calamine) for reading Excel files in the frontend |
| Shared         | `shared` crate with app name and brand colors used by both sides |
| Architecture   | Domain-Driven Design, with backend code split into domain crates |
| Infra          | Docker Compose (Postgres 18, Redis 8, two API instances, nginx), [Cloudflare Tunnel](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/), [GitHub Actions](https://github.com/features/actions) for deployment |
| Build          | [Makefile](Makefile), Dioxus CLI 0.7.9 |

## 📁 Project structure

```
crm_wiseworkspace/
├── backend/                 # axum API (bin: api), split into domain crates
│   ├── crates/              # identity, leads, clients, proposals, contracts, documents,
│   │                        # finance, messaging, planning, reporting, automation, audit, ...
│   ├── migrations/          # sqlx migrations
│   └── tests/
├── frontend/                # Dioxus web app
│   ├── assets/
│   │   ├── design.css       # the ONE stylesheet for the whole app
│   │   ├── fonts/           # Inter (self-hosted)
│   │   ├── icons/           # Lucide SVGs (added with `make add-icon`)
│   │   └── images/          # company logo, Owly the mascot
│   └── src/
│       ├── assets.rs        # every asset!() constant lives here
│       ├── components/      # buttons, hyperlink, icons, layout, ...
│       ├── views/           # pages (auth, portal, staff)
│       └── routes.rs
├── shared/                  # APP_NAME + brand colors
├── report-export-service/   # report export service (see Proto/report-export.proto)
├── infra/                   # docker compose files, Dockerfiles, nginx, deploy scripts
├── docs/                    # ADRs, architecture, domain notes, runbooks
└── Makefile
```

## 🚀 Getting started

### Requirements

- [Rust](https://rustup.rs) (stable) with the `wasm32-unknown-unknown` target
- Dioxus CLI **0.7.9** (must match the `dioxus` version in `frontend/Cargo.toml`)
- [Docker Desktop](https://www.docker.com/products/docker-desktop/)

```bash
rustup target add wasm32-unknown-unknown
cargo install cargo-binstall
cargo binstall dioxus-cli@0.7.9 --force -y
```

> **macOS note:** if you have Homebrew Deno installed, its `dx` can shadow Dioxus's `dx`.
> The Makefile already uses `~/.cargo/bin/dx`, so `make` commands are safe.

### Config

```bash
cp config.example.toml config.toml
# fill in real values; generate the JWT secret with:
openssl rand -hex 32
```

`config.toml` and `config.local.toml` are gitignored. **Never commit them.**

### Run it

| Command | What it does |
|---------|--------------|
| `make run-local` | **Day-to-day dev.** Postgres + Redis in Docker, API and frontend on your machine with hot reload. API at `http://localhost:3000`, app at `http://localhost:8081`. Ctrl+C stops both. |
| `make local-down` | Stop the local Postgres/Redis containers |
| `make run` | Full Docker stack (API x2, nginx, Postgres, Redis) + Cloudflare tunnel, at `http://localhost:8080` |
| `make docker-rebuild` | Rebuild every image from scratch (slow) |
| `make down` / `make logs` / `make ps` | Stop, follow logs, show status |
| `make tunnel-url` | Show the public tunnel URL |
| `make add-icon <name...>` | Download Lucide icons, e.g. `make add-icon eye eye-off` |

## 🎨 Frontend conventions

- **Pure CSS only, no Tailwind.** All styles go in `frontend/assets/design.css`, which is loaded once in `App`.
  Components don't inject their own `<style>`.
- **Brand colors** are CSS variables at the top of `design.css` (`--blue`, `--blue-light`, `--blue-dark`, ...).
  Keep them in sync with the constants in `shared/src/lib.rs`.
- **Assets** (images, fonts, the stylesheet) are declared only in `frontend/src/assets.rs`.
  Import them from there: `use crate::assets::{OWLY, COMPANY_LOGO};`
- **Icons** come from [lucide.dev](https://lucide.dev/icons). Add one with `make add-icon <name>`, then use it:
  ```rust
  Icon { svg: icons::EYE, size: 18 }
  ```
  Don't edit the generated lines at the bottom of `components/icons/mod.rs` by hand.
- Reuse the shared components (`PrimaryButton`, `SecondaryButton`, `Hyperlink`, `Icon`) instead of
  styling new buttons or links from scratch.
- **Owly** 🦉 is our mascot. He greets users on the auth pages and on the 404 page.

### Auth pages without a backend

The auth endpoints (`login`, `request-access`, `forgot-password`, `verify-otp`, `reset-password`) aren't built yet.
`MOCK_AUTH_BACKEND` at the top of `frontend/src/views/auth/auth.rs` is `true` for now, so you can click
through every auth page without the API. Set it to `false` once the endpoints exist.

## 🤝 Contributing

1. Branch off `developement` and open your pull request back into it.
2. Keep pull requests small and focused on one thing.
3. Run before pushing:
   ```bash
   cargo fmt --all
   cargo clippy --workspace
   cargo test --workspace
   ```
4. Use [Conventional Commits](https://www.conventionalcommits.org):
   `feat(frontend): ...`, `fix(backend): ...`, `chore(infra): ...`, `docs: ...`
5. Write down bigger decisions as an ADR in `docs/adr/`.

## 📄 License

Licensed under the [Apache License 2.0](LICENSE).

---

<p align="center">Built with ❤️ for the WISE Immigration and Study Services team.</p>