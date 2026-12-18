# Programming Principles: SOLID, DRY, KISS

> Instructions for AI coding assistants (Cursor, Claude, Copilot, etc.).
> Apply these rules whenever you write, review, or refactor code in this project.
> Stack context: Rust (Axum, SQLx, Tokio) backend, Next.js (TypeScript) frontend, PostgreSQL.

## 0. How to apply these rules

1. Prefer the simplest code that meets the current requirement (KISS) over speculative flexibility.
2. When principles conflict, choose simplicity first, then DRY, then extensibility.
3. Do not refactor unrelated code. Apply the rules to code you are writing or changing.
4. Match the existing layout and naming of the module you are editing.
5. If a rule would make the change much larger than asked, make the requested change and mention the improvement in a short note instead.

---

## 1. SOLID

### S: Single Responsibility

**Rule:** a module, struct, or function has one reason to change.

DO:
- Separate validation, business rules, persistence, and transport (HTTP) concerns.
- Keep domain types free of I/O. Pass in results of I/O as plain values.
- Keep functions short enough to read in one screen. Split when a function does two nameable things.

DON'T:
- Put validation, SQL, audit writes, notifications, and response building in one handler.
- Let domain logic import `sqlx`, `redis`, `axum`, or hashing crates.

Example (Rust):

```rust
// Good: the domain decides; the caller supplies the outcome of the password check.
impl StaffAccount {
    pub fn authenticate(
        &mut self,
        password_matches: bool,
        now: OffsetDateTime,
    ) -> Result<AuthenticatedStaff, LoginRejection> { /* rules only */ }
}
```

Layout to follow for each module:

```
modules/<name>/
  domain/          # entities, value objects, rules (no I/O)
  application/     # use cases / handlers, ports (traits)
  infrastructure/  # Postgres repo, Redis, HTTP clients (implements ports)
```

### O: Open/Closed

**Rule:** add behavior by adding code (new `impl`, new enum variant), not by editing stable logic in many places.

DO:
- Use a trait when there are, or are certain to be, two or more implementations (for example messaging channels, payment providers).
- Use `enum` plus `match` when the set of cases is small, closed, and known.

DON'T:
- Repeat `match kind_string { ... }` in many files. Centralize it behind one type or trait.
- Create a trait for a single implementation with no planned second one.

Example:

```rust
pub trait ChannelAdapter {
    async fn send(&self, msg: OutboundMessage) -> Result<ProviderId, SendError>;
    fn parse_inbound(&self, body: &[u8]) -> Result<InboundMessage, ParseError>;
}
// Adding Viber = a new impl, not another branch in existing code.
```

### L: Liskov Substitution

**Rule:** every implementation of a trait must be usable wherever the trait is accepted, with the documented behavior.

DO:
- Document the contract on the trait (what a miss, an error, or an empty result means).
- Make caches return "not found" as a normal value, not an error.
- Write the same contract tests for every implementation (real and fake).

DON'T:
- Use `unimplemented!()`, `todo!()`, or `panic!()` in a trait implementation.
- Narrow what an implementation accepts or silently ignore parts of the contract.

### I: Interface Segregation

**Rule:** traits are small and shaped by what callers need.

DO:
- Split ports by capability (`PasswordVerifier`, `AccessTokenIssuer`, `SessionIndex`).
- Make a handler depend only on the traits it calls.

DON'T:
- Create one large "Services" trait with many unrelated methods.
- Force a fake or mock to implement methods the test never uses.

### D: Dependency Inversion

**Rule:** business logic depends on abstractions (traits). Infrastructure is plugged in at the edge (main/wiring).

DO:
- Make handlers generic over their ports, or accept trait objects, and construct concrete types only in `main`/wiring.
- Inject the clock (`Clock` trait) instead of calling `now()` inside domain code.
- Inject randomness and ID generation where tests need determinism.

DON'T:
- Call `sqlx::query(...)` or `redis::cmd(...)` inside domain or use-case logic.
- Read environment variables or config deep in the code. Load config once and pass values in.

Example:

```rust
pub struct LoginHandler<R, P, T, C> { repo: R, passwords: P, tokens: T, clock: C }
// R: StaffAccountRepository, P: PasswordVerifier, T: AccessTokenIssuer, C: Clock
```

---

## 2. DRY: Don't Repeat Yourself

**Rule:** each piece of knowledge (a business rule, format, constant, query shape) has one authoritative home.

DO:
- Extract shared helpers when the same *knowledge* appears in three places (rule of three). Two copies are acceptable until a third appears.
- Keep one definition for cross-cutting concerns: auth header parsing, UUID validation, client IP extraction, error response shape, pagination, audit logging.
- Define shared API errors once and implement `IntoResponse` for them.
- Keep money as integer minor units plus an ISO 4217 currency code, defined once in a shared type.
- Use database triggers or shared functions for repeated table behavior (`updated_at`, archive on delete).

DON'T:
- Copy-paste helper functions between route files.
- Merge code that only looks alike but changes for different reasons. Wrong abstraction costs more than duplication.
- Hardcode the same literal (status strings, role codes, limits) in many places. Use constants or enums.

Example:

```rust
// api/src/http/mod.rs: one copy, imported everywhere
pub fn bearer(headers: &HeaderMap) -> Option<String> { /* ... */ }

pub struct ApiError { status: StatusCode, code: &'static str, message: String }
impl IntoResponse for ApiError { /* single place to change the error format */ }
```

Checklist before adding a helper:
1. Does a helper for this already exist? Search first.
2. Is this the same rule, or only similar-looking text?
3. Will both callers change together? If yes, share it.

---

## 3. KISS: Keep It Simple

**Rule:** choose the simplest design that satisfies today's real requirement.

DO:
- Prefer plain functions and structs. Add a trait or generic only when there are two real uses.
- Prefer `enum` and `match` over clever generic machinery for small closed sets.
- Use one way to do each thing: one error type per layer, one pagination style (keyset), one ID format (UUID), one API style per boundary.
- Use boring, well-known libraries already in the project before adding a new dependency.
- Name things for what they do. Write comments for *why*, not *what*.
- Return early. Keep nesting shallow. Handle errors with `?`.

DON'T:
- Add abstractions, config flags, or extension points for imagined future needs.
- Add dependencies for a few lines of code.
- Introduce microservices, message brokers, Kubernetes, or extra protocols without a measured need.
- Mix several API styles (REST, GraphQL, gRPC) without a documented decision.

Complexity budget: if a change adds a new layer, crate, trait, or dependency, state the reason in one sentence in the PR or commit message.

---

## 4. Rust-specific guidance

- Make illegal states unrepresentable: use enums and newtypes (`StaffId(Uuid)`, `Email(String)`) instead of raw `String`/`Uuid`.
- Parse and validate at the boundary into typed values. Inner code assumes valid data.
- Use `Result` with typed errors. Do not use `unwrap()`/`expect()` in request paths.
- Keep SQL in the repository layer. Use parameter binding, never string-built queries from user input.
- Keep handlers thin: authenticate, parse, call a use case, map the result to a response.
- Never log secrets, tokens, document contents, or message bodies.
- Write unit tests for domain rules with a fixed clock and no database. Write integration tests for repositories.

## 5. TypeScript / Next.js guidance

- Keep server-side authorization authoritative. The UI only reflects it.
- Validate all external input with a schema (Zod) at the boundary and share the inferred types.
- Keep components small and single-purpose. Move data fetching and business logic into hooks or services, not JSX.
- Do not duplicate API types by hand. Generate or share them from one source.
- Prefer composition over deep prop drilling or large "god" components.

## 6. Refactoring triggers

Refactor (in a separate, small change) when you see:

| Signal | Likely violation | Action |
|---|---|---|
| Function longer than one screen with several concerns | S | Split by responsibility |
| Repeated `match` on the same type in several files | O | Introduce a trait or one central enum method |
| Mock or impl with `unimplemented!()` | L, I | Shrink the trait or fix the impl |
| Domain code imports a database or HTTP crate | D | Introduce a port, move I/O to infrastructure |
| Same helper copied three times | DRY | Extract to a shared module |
| Abstraction with one implementation and no plan for more | KISS | Inline it |
| New dependency for trivial functionality | KISS | Remove it |

## 7. Review checklist

Before finishing any change, confirm:

- [ ] Can I describe each changed module's job in one sentence? (S)
- [ ] Can a new case be added without editing existing logic? (O)
- [ ] Can every dependency be replaced by a fake in tests? (L, D)
- [ ] Does any trait expose methods its callers do not need? (I)
- [ ] Is each rule or helper defined in exactly one place? (DRY)
- [ ] Is this the simplest solution that works now? (KISS)
- [ ] Do the changes follow the existing project structure and naming?
- [ ] Are there tests for new behavior, and no secrets in logs?

## 8. Output expectations for the AI

- Make the smallest change that fully solves the request.
- Reuse existing helpers and types. Search the codebase before creating new ones.
- Explain trade-offs briefly when a rule was intentionally not followed.
- Flag, but do not silently rewrite, violations found in code outside the request.