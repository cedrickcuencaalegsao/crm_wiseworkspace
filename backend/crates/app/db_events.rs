#![allow(dead_code)] // shared by the migrate, api and seed binaries; each uses a different part
//! Database event logging and confirmation helpers shared by the migrate binary,
//! the api binary (startup migrations) and the seed binary.
//!
//! Logs go to stdout with a [db] prefix and a UTC timestamp. A confirmation is
//! skipped only when --yes, DB_CONFIRM=1 or CONFIRM=yes is passed explicitly.

use std::collections::BTreeMap;
use std::io::{self, BufRead, IsTerminal, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sqlx::{migrate::Migrator, PgPool};

const LOG_PREFIX: &str = "[db]";

/// Current UTC time as YYYY-MM-DD HH:MM:SS UTC.
pub fn timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d: Duration| d.as_secs())
        .unwrap_or(0);
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (year, month, day) = civil_from_days(days as i64);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// Days since 1970-01-01 to a proleptic Gregorian (year, month, day).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub fn log(message: &str) {
    println!("{LOG_PREFIX} {} {message}", timestamp());
}

pub fn target(db: &crate::config::DatabaseConfig) -> String {
    format!("{}:{}/{}", db.host, db.port, db.name)
}

// ---------- migration status ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedMigration {
    pub version: i64,
    pub success: bool,
}

/// Rows in _sqlx_migrations, or an empty list when the table does not exist yet (fresh database).
pub async fn applied_migrations(db: &PgPool) -> Result<Vec<AppliedMigration>, sqlx::Error> {
    let exists: bool =
        sqlx::query_scalar("SELECT to_regclass('public._sqlx_migrations') IS NOT NULL")
            .fetch_one(db)
            .await?;
    if !exists {
        return Ok(Vec::new());
    }
    let rows: Vec<(i64, bool)> =
        sqlx::query_as("SELECT version, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(version, success): (i64, bool)| AppliedMigration { version, success })
        .collect())
}

/// One migration that is embedded in the binary but not yet recorded as applied.
#[derive(Debug)]
pub struct PendingMigration<'a> {
    pub version: i64,
    pub description: &'a str,
    pub actions: Vec<String>,
    pub critical: Vec<String>,
}

pub fn pending_migrations<'a>(
    migrator: &'a Migrator,
    applied: &[AppliedMigration],
) -> Vec<PendingMigration<'a>> {
    migrator
        .iter()
        .filter(|migration: &&sqlx::migrate::Migration| {
            migration.migration_type.is_up_migration()
                && !applied
                    .iter()
                    .any(|row: &AppliedMigration| row.version == migration.version && row.success)
        })
        .map(|migration: &sqlx::migrate::Migration| {
            let statements = split_statements(migration.sql.as_str());
            PendingMigration {
                version: migration.version,
                description: migration.description.as_ref(),
                actions: summarize_actions(&statements),
                critical: critical_statements(&statements),
            }
        })
        .collect()
}

fn applied_versions(applied: &[AppliedMigration]) -> impl Iterator<Item = i64> + '_ {
    applied
        .iter()
        .filter(|row: &&AppliedMigration| row.success)
        .map(|row: &AppliedMigration| row.version)
}

fn applied_count(applied: &[AppliedMigration]) -> usize {
    applied_versions(applied).count()
}

fn latest(applied: &[AppliedMigration]) -> String {
    applied_versions(applied)
        .max()
        .map(|version: i64| format!("{version:04}"))
        .unwrap_or_else(|| "none".to_owned())
}

/// Logs the applied state and every pending migration with its DDL summary.
pub fn log_migration_plan(
    target: &str,
    embedded: usize,
    applied: &[AppliedMigration],
    pending: &[PendingMigration<'_>],
) {
    log(&format!("target database: {target}"));
    if applied.is_empty() {
        log("applied migrations: none (_sqlx_migrations does not exist yet or is empty)");
    } else {
        log(&format!(
            "applied migrations: {} of {embedded} embedded, latest version {}",
            applied_count(applied),
            latest(applied)
        ));
    }
    for row in applied
        .iter()
        .filter(|row: &&AppliedMigration| !row.success)
    {
        log(&format!(
            "WARNING: migration {:04} is recorded as failed; it must be fixed before migrating",
            row.version
        ));
    }
    if pending.is_empty() {
        log(&format!(
            "database is already up to date ({} migrations applied)",
            applied_count(applied)
        ));
        return;
    }
    log(&format!("pending migrations: {}", pending.len()));
    for migration in pending {
        let actions = if migration.actions.is_empty() {
            "no schema statements found".to_owned()
        } else {
            migration.actions.join("; ")
        };
        log(&format!(
            "  {:04} {}: {actions}",
            migration.version, migration.description
        ));
    }
}

/// Logs migrations that were applied by this run, then the new state.
pub fn log_migration_result(
    before: &[AppliedMigration],
    after: &[AppliedMigration],
    migrator: &Migrator,
    elapsed: Duration,
) {
    let descriptions: BTreeMap<i64, &str> = migrator
        .iter()
        .map(|migration: &sqlx::migrate::Migration| {
            (migration.version, migration.description.as_ref())
        })
        .collect();
    let new: Vec<&AppliedMigration> = after
        .iter()
        .filter(|row: &&AppliedMigration| {
            !before
                .iter()
                .any(|old: &AppliedMigration| old.version == row.version && old.success)
        })
        .collect();
    for row in &new {
        log(&format!(
            "  applied {:04} {} ({})",
            row.version,
            descriptions.get(&row.version).copied().unwrap_or(""),
            if row.success { "success" } else { "FAILED" }
        ));
    }
    log(&format!(
        "migrations finished: {} newly applied, {} applied in total, latest version {}, took {:.2}s",
        new.len(),
        applied_count(after),
        latest(after),
        elapsed.as_secs_f64()
    ));
}

// ---------- SQL inspection ----------

/// Splits SQL into statements on semicolons, ignoring those inside comments, quoted
/// strings, quoted identifiers and dollar-quoted bodies. Comments are removed.
pub fn split_statements(sql: &str) -> Vec<String> {
    let chars: Vec<char> = sql.chars().collect();
    let mut statements = Vec::new();
    let mut current = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '-' && next == Some('-') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            current.push(' ');
        } else if c == '/' && next == Some('*') {
            i += 2;
            let mut depth = 1;
            while i < chars.len() && depth > 0 {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            current.push(' ');
        } else if c == '\'' || c == '"' {
            let end = skip_quoted(&chars, i, c);
            current.extend(&chars[i..end]);
            i = end;
        } else if c == '$' {
            match dollar_tag(&chars, i) {
                Some(tag) => {
                    let end = dollar_body_end(&chars, i, &tag);
                    current.extend(&chars[i..end]);
                    i = end;
                }
                None => {
                    current.push(c);
                    i += 1;
                }
            }
        } else if c == ';' {
            push_statement(&mut statements, &current);
            current.clear();
            i += 1;
        } else {
            current.push(c);
            i += 1;
        }
    }
    push_statement(&mut statements, &current);
    statements
}

fn push_statement(statements: &mut Vec<String>, raw: &str) {
    let normalized = raw.split_whitespace().collect::<Vec<&str>>().join(" ");
    if !normalized.is_empty() {
        statements.push(normalized);
    }
}

/// Index just after the quoted text that starts at start with quote q.
fn skip_quoted(chars: &[char], start: usize, q: char) -> usize {
    let mut i = start + 1;
    while i < chars.len() {
        if chars[i] == q {
            if chars.get(i + 1) == Some(&q) {
                i += 2;
                continue;
            }
            return i + 1;
        }
        i += 1;
    }
    chars.len()
}

/// Index just after the dollar-quoted body that starts at start.
fn dollar_body_end(chars: &[char], start: usize, tag: &[char]) -> usize {
    let body_start = start + tag.len();
    (body_start..chars.len().saturating_sub(tag.len() - 1))
        .find(|&k: &usize| chars[k..k + tag.len()] == *tag)
        .map(|k: usize| k + tag.len())
        .unwrap_or(chars.len())
        .min(chars.len())
}

/// The dollar-quote tag (a dollar, a name, a dollar, or two dollars) starting at start.
fn dollar_tag(chars: &[char], start: usize) -> Option<Vec<char>> {
    let mut j = start + 1;
    while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
        if j == start + 1 && chars[j].is_ascii_digit() {
            return None;
        }
        j += 1;
    }
    if chars.get(j) == Some(&'$') {
        Some(chars[start..=j].to_vec())
    } else {
        None
    }
}

/// Words outside quotes (unquoted identifiers are case-insensitive in SQL, but names keep their case), plus parenthesis tokens. Quoted text and bodies stay one token.
fn words(statement: &str) -> Vec<String> {
    let chars: Vec<char> = statement.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == ',' {
            i += 1;
        } else if c == '(' || c == ')' {
            out.push(c.to_string());
            i += 1;
        } else if c == '\'' || c == '"' {
            let end = skip_quoted(&chars, i, c);
            out.push(chars[i..end].iter().collect());
            i = end;
        } else if c == '$' && dollar_tag(&chars, i).is_some() {
            let tag = dollar_tag(&chars, i).unwrap_or_default();
            i = dollar_body_end(&chars, i, &tag);
            out.push("<body>".to_owned());
        } else {
            let start = i;
            while i < chars.len()
                && !chars[i].is_whitespace()
                && !matches!(chars[i], ',' | '(' | ')' | ';')
            {
                i += 1;
            }
            if i == start {
                i += 1;
            } else {
                out.push(chars[start..i].iter().collect::<String>());
            }
        }
    }
    out
}

/// Token at index upper-cased for keyword comparison, empty when missing.
fn word(tokens: &[String], index: usize) -> String {
    tokens
        .get(index)
        .map(|token: &String| token.to_uppercase())
        .unwrap_or_default()
}

/// Object name at index, without surrounding double quotes, or ? when missing.
fn name_at(tokens: &[String], index: usize) -> String {
    tokens
        .get(index)
        .map(|token: &String| token.trim_matches('"').to_owned())
        .unwrap_or_else(|| "?".to_owned())
}

/// Skips IF EXISTS, IF NOT EXISTS, CONCURRENTLY and ONLY starting at index.
fn skip_modifiers(tokens: &[String], mut index: usize) -> usize {
    loop {
        match word(tokens, index).as_str() {
            "IF" => {
                index += if word(tokens, index + 1) == "NOT" {
                    3
                } else {
                    2
                };
            }
            "CONCURRENTLY" | "ONLY" => index += 1,
            _ => return index,
        }
    }
}

fn names_until(tokens: &[String], from: usize, stop: &[&str]) -> String {
    tokens[from.min(tokens.len())..]
        .iter()
        .take_while(|token: &&String| !stop.iter().any(|s: &&str| token.eq_ignore_ascii_case(s)))
        .map(|token: &String| token.trim_matches('"').to_owned())
        .collect::<Vec<String>>()
        .join(", ")
}

fn position_after(tokens: &[String], from: usize, keyword: &str) -> Option<usize> {
    tokens
        .iter()
        .skip(from)
        .position(|token: &String| token.eq_ignore_ascii_case(keyword))
        .map(|offset: usize| from + offset + 1)
}

/// Object kind of a CREATE statement, skipping OR REPLACE and CONSTRAINT.
fn create_object_keyword(t: &[String]) -> String {
    let mut i = 1;
    if word(t, i) == "OR" && word(t, i + 1) == "REPLACE" {
        i += 2;
    }
    if word(t, i) == "CONSTRAINT" {
        i += 1;
    }
    word(t, i)
}

/// Short description of what one statement does, for the migration log.
fn describe(statement: &str) -> String {
    let t = words(statement);
    match (word(&t, 0).as_str(), word(&t, 1).as_str()) {
        ("CREATE", "TABLE") => format!("CREATE TABLE {}", name_at(&t, skip_modifiers(&t, 2))),
        ("CREATE", "UNLOGGED") => format!("CREATE TABLE {}", name_at(&t, skip_modifiers(&t, 3))),
        ("CREATE", "INDEX") | ("CREATE", "UNIQUE") => {
            let unique = word(&t, 1) == "UNIQUE";
            let name_pos = skip_modifiers(&t, if unique { 3 } else { 2 });
            let table = position_after(&t, name_pos, "ON")
                .map(|at: usize| name_at(&t, at))
                .unwrap_or_else(|| "?".to_owned());
            format!(
                "CREATE {}INDEX {} ON {table}",
                if unique { "UNIQUE " } else { "" },
                name_at(&t, name_pos)
            )
        }
        ("CREATE", "EXTENSION") => {
            format!("CREATE EXTENSION {}", name_at(&t, skip_modifiers(&t, 2)))
        }
        ("CREATE", _) if create_object_keyword(&t) == "TRIGGER" => {
            let at = position_after(&t, 1, "TRIGGER").unwrap_or(2);
            let table = position_after(&t, at, "ON")
                .map(|on: usize| name_at(&t, on))
                .unwrap_or_else(|| "?".to_owned());
            format!("CREATE TRIGGER {} ON {table}", name_at(&t, at))
        }
        ("CREATE", _) if matches!(create_object_keyword(&t).as_str(), "FUNCTION" | "PROCEDURE") => {
            let at = position_after(&t, 1, "FUNCTION").unwrap_or(2);
            format!("CREATE FUNCTION {}", name_at(&t, at))
        }
        ("CREATE", kind) => format!("CREATE {kind} {}", name_at(&t, skip_modifiers(&t, 2))),
        ("ALTER", "TABLE") => describe_alter(&t),
        ("DROP", kind) => format!(
            "DROP {kind} {}",
            names_until(&t, skip_modifiers(&t, 2), &["CASCADE", "RESTRICT"])
        ),
        ("TRUNCATE", _) => {
            let at = if word(&t, 1) == "TABLE" { 2 } else { 1 };
            format!(
                "TRUNCATE {}",
                names_until(
                    &t,
                    skip_modifiers(&t, at),
                    &["RESTART", "CONTINUE", "CASCADE", "RESTRICT"]
                )
            )
        }
        ("INSERT", "INTO") => format!("INSERT INTO {}", name_at(&t, 2)),
        ("UPDATE", _) => format!(
            "UPDATE {}",
            name_at(&t, if word(&t, 1) == "ONLY" { 2 } else { 1 })
        ),
        ("DELETE", "FROM") => format!(
            "DELETE FROM {}",
            name_at(&t, if word(&t, 2) == "ONLY" { 3 } else { 2 })
        ),
        ("COMMENT", "ON") => format!("COMMENT ON {} {}", word(&t, 2), name_at(&t, 3)),
        ("DO", _) => "DO block".to_owned(),
        _ => t.iter().take(3).cloned().collect::<Vec<String>>().join(" "),
    }
}

fn describe_alter(t: &[String]) -> String {
    let at = skip_modifiers(t, 2);
    let table = name_at(t, at);
    let mut parts: Vec<String> = Vec::new();
    let mut i = at + 1;
    while i < t.len() {
        match word(t, i).as_str() {
            "ADD" => {
                let (kind, mut j) = match word(t, i + 1).as_str() {
                    "COLUMN" => ("ADD COLUMN", i + 2),
                    "CONSTRAINT" => ("ADD CONSTRAINT", i + 2),
                    "PRIMARY" | "FOREIGN" | "UNIQUE" | "CHECK" => ("ADD CONSTRAINT", i + 1),
                    _ => ("ADD COLUMN", i + 2),
                };
                j = skip_modifiers(t, j);
                parts.push(format!("{kind} {}", name_at(t, j)));
                i = j + 1;
            }
            "DROP" => {
                let (kind, j) = match word(t, i + 1).as_str() {
                    "COLUMN" => ("DROP COLUMN", i + 2),
                    "CONSTRAINT" => ("DROP CONSTRAINT", i + 2),
                    _ => ("DROP COLUMN", i + 1),
                };
                let j = skip_modifiers(t, j);
                parts.push(format!("{kind} {}", name_at(t, j)));
                i = j + 1;
            }
            "ALTER" if word(t, i + 1) == "COLUMN" => {
                let change = match (word(t, i + 3).as_str(), word(t, i + 4).as_str()) {
                    ("TYPE", _) | ("SET", "DATA") => "TYPE",
                    ("SET", "DEFAULT") => "SET DEFAULT",
                    ("DROP", "DEFAULT") => "DROP DEFAULT",
                    ("SET", "NOT") => "SET NOT NULL",
                    ("DROP", "NOT") => "DROP NOT NULL",
                    _ => "changed",
                };
                parts.push(format!("ALTER COLUMN {} {change}", name_at(t, i + 2)));
                i += 3;
            }
            "RENAME" => {
                parts.push("RENAME".to_owned());
                i += 1;
            }
            _ => i += 1,
        }
    }
    if parts.is_empty() {
        format!("ALTER TABLE {table}")
    } else {
        format!("ALTER TABLE {table} ({})", parts.join(", "))
    }
}

/// DDL/DML summary of a migration, one entry per statement.
pub fn summarize_actions(statements: &[String]) -> Vec<String> {
    statements
        .iter()
        .map(|statement: &String| describe(statement))
        .collect()
}

/// Destructive statements: dropping tables, columns or schemas, truncating, deleting
/// every row of a table, and changing a column type.
pub fn critical_statements(statements: &[String]) -> Vec<String> {
    statements
        .iter()
        .filter_map(|statement: &String| {
            let t = words(statement);
            let reason = match (word(&t, 0).as_str(), word(&t, 1).as_str()) {
                ("DROP", "TABLE") => Some("drops a table"),
                ("DROP", "SCHEMA") => Some("drops a schema"),
                ("TRUNCATE", _) => Some("removes all rows"),
                ("DELETE", "FROM")
                    if !t
                        .iter()
                        .any(|token: &String| token.eq_ignore_ascii_case("WHERE")) =>
                {
                    Some("deletes all rows (no WHERE)")
                }
                ("ALTER", "TABLE") if drops_column(&t) => Some("drops a column"),
                ("ALTER", "TABLE") if alters_column_type(&t) => Some("changes a column type"),
                _ => None,
            }?;
            let short: String = statement.chars().take(160).collect();
            Some(format!("{} [{reason}]: {short}", describe(statement)))
        })
        .collect()
}

fn drops_column(t: &[String]) -> bool {
    t.windows(2).any(|pair: &[String]| {
        pair[0].eq_ignore_ascii_case("DROP")
            && (pair[1].eq_ignore_ascii_case("COLUMN")
                || !matches!(
                    pair[1].to_uppercase().as_str(),
                    "CONSTRAINT" | "DEFAULT" | "NOT" | "EXPRESSION" | "IDENTITY"
                ))
    })
}

fn alters_column_type(t: &[String]) -> bool {
    (0..t.len()).any(|i: usize| {
        if !t[i].eq_ignore_ascii_case("ALTER") {
            return false;
        }
        // COLUMN is optional in ALTER TABLE ... ALTER [COLUMN] name ...
        let name_at = if t
            .get(i + 1)
            .is_some_and(|w: &String| w.eq_ignore_ascii_case("COLUMN"))
        {
            i + 2
        } else {
            i + 1
        };
        let rest = &t[(name_at + 1).min(t.len())..];
        let end = rest
            .iter()
            .position(|token: &String| {
                token.eq_ignore_ascii_case("ALTER")
                    || token.eq_ignore_ascii_case("ADD")
                    || token.eq_ignore_ascii_case("DROP")
            })
            .unwrap_or(rest.len());
        let clause = &rest[..end];
        clause
            .first()
            .is_some_and(|t: &String| t.eq_ignore_ascii_case("TYPE"))
            || clause.windows(3).any(|tri: &[String]| {
                tri[0].eq_ignore_ascii_case("SET")
                    && tri[1].eq_ignore_ascii_case("DATA")
                    && tri[2].eq_ignore_ascii_case("TYPE")
            })
    })
}

// ---------- confirmation ----------

/// True when the caller explicitly allowed critical actions.
pub fn bypass_requested() -> bool {
    std::env::args().any(|arg: String| arg == "--yes" || arg == "-y")
        || std::env::var("DB_CONFIRM").as_deref() == Ok("1")
        || std::env::var("CONFIRM")
            .map(|value: String| value.eq_ignore_ascii_case("yes"))
            .unwrap_or(false)
}

/// Asks the operator to type yes or the database name.
/// Ok when confirmed or explicitly bypassed, an error otherwise.
pub fn confirm(action: &str, db_name: &str) -> Result<(), String> {
    if bypass_requested() {
        log(&format!(
            "confirmation for '{action}' skipped (--yes / DB_CONFIRM=1 / CONFIRM=yes)"
        ));
        return Ok(());
    }
    if !io::stdin().is_terminal() {
        return Err(format!(
            "'{action}' needs confirmation, but input is not interactive; re-run with --yes or DB_CONFIRM=1"
        ));
    }
    print!(
        "{LOG_PREFIX} Type 'yes' or the database name '{db_name}' to {action}, anything else cancels: "
    );
    io::stdout().flush().ok();
    let mut answer = String::new();
    io::stdin()
        .lock()
        .read_line(&mut answer)
        .map_err(|e: io::Error| format!("could not read confirmation: {e}"))?;
    let answer = answer.trim();
    if answer.eq_ignore_ascii_case("yes") || answer == db_name {
        log("confirmed");
        Ok(())
    } else {
        Err(format!("'{action}' cancelled"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_on_semicolons_outside_strings_comments_and_bodies() {
        let sql = "-- comment; with semicolon\nCREATE TABLE a (x text DEFAULT 'a;b');\n\
                   /* block; /* nested; */ */\n\
                   CREATE FUNCTION f() RETURNS trigger AS $body$ BEGIN; END; $body$ LANGUAGE plpgsql;\n\
                   CREATE FUNCTION g() RETURNS int AS $$ SELECT 1; $$ LANGUAGE sql;";
        let statements = split_statements(sql);
        assert_eq!(statements.len(), 3, "{statements:?}");
        assert!(statements[0].starts_with("CREATE TABLE a"));
        assert!(statements[1].contains("BEGIN; END;"));
    }

    #[test]
    fn summarizes_create_alter_index_and_trigger() {
        let statements = split_statements(
            "CREATE TABLE IF NOT EXISTS leads (id int);\n\
             ALTER TABLE leads\n  -- note\n  ADD COLUMN a TEXT,\n  ADD COLUMN b INT;\n\
             CREATE UNIQUE INDEX idx_a ON leads (a);\n\
             CREATE TRIGGER trg_a BEFORE UPDATE ON leads FOR EACH ROW EXECUTE FUNCTION f();",
        );
        assert_eq!(
            summarize_actions(&statements),
            vec![
                "CREATE TABLE leads",
                "ALTER TABLE leads (ADD COLUMN a, ADD COLUMN b)",
                "CREATE UNIQUE INDEX idx_a ON leads",
                "CREATE TRIGGER trg_a ON leads",
            ]
        );
    }

    #[test]
    fn detects_critical_statements() {
        let critical = |sql: &str| critical_statements(&split_statements(sql)).len();
        assert_eq!(critical("DROP TABLE leads;"), 1);
        assert_eq!(critical("DROP TABLE IF EXISTS a, b CASCADE;"), 1);
        assert_eq!(critical("DROP SCHEMA public CASCADE;"), 1);
        assert_eq!(critical("ALTER TABLE leads DROP COLUMN phone;"), 1);
        assert_eq!(critical("ALTER TABLE leads DROP phone;"), 1);
        assert_eq!(critical("TRUNCATE leads;"), 1);
        assert_eq!(critical("DELETE FROM leads;"), 1);
        assert_eq!(
            critical("ALTER TABLE leads ALTER COLUMN phone TYPE VARCHAR(20);"),
            1
        );
        assert_eq!(
            critical("ALTER TABLE leads ALTER phone SET DATA TYPE text;"),
            1
        );
        assert_eq!(critical("DELETE FROM leads WHERE id = 1;"), 0);
        assert_eq!(
            critical("ALTER TABLE leads DROP CONSTRAINT leads_check;"),
            0
        );
        assert_eq!(
            critical(
                "ALTER TABLE leads ALTER COLUMN a SET DEFAULT '', ALTER COLUMN b SET NOT NULL;"
            ),
            0
        );
        assert_eq!(
            critical("CREATE TABLE t (deleted_at timestamptz, note text DEFAULT 'DROP TABLE x');"),
            0
        );
        assert_eq!(critical("CREATE INDEX i ON t (a); -- DROP TABLE t"), 0);
    }

    #[test]
    fn existing_migrations_have_no_critical_statements() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/database/migrations");
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e: &std::ffi::OsStr| e.to_str()) != Some("sql") {
                continue;
            }
            let sql = std::fs::read_to_string(&path).unwrap();
            let statements = split_statements(&sql);
            let critical = critical_statements(&statements);
            assert!(critical.is_empty(), "{}: {critical:?}", path.display());
            println!(
                "{}: {}",
                path.file_name().unwrap().to_string_lossy(),
                summarize_actions(&statements).join("; ")
            );
        }
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_808), (2026, 12, 21));
    }
}
