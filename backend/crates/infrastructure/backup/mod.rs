//! Automatic backup worker: backs up the PostgreSQL database with `pg_dump`
//! every hour of uptime.
//!
//! The first backup runs one hour after the worker starts, then every hour
//! after that. Each backup is written as a `pg_dump` custom-format file
//! (`wise-crm-<UTC timestamp>.dump`) into `BACKUP_DIR`, or `/home/app/backups`
//! when `BACKUP_DIR` is not set. The database password is passed to `pg_dump`
//! through `PGPASSWORD` and is never logged.

use std::{env, path::PathBuf, time::Duration};

use tracing::{error, info, warn};

/// Time between automatic backups: 1 hour of uptime.
pub const BACKUP_INTERVAL: Duration = Duration::from_secs(60 * 60);

const DEFAULT_BACKUP_DIR: &str = "/home/app/backups";

/// Database connection details for `pg_dump`. No `Debug` derive, so the
/// password cannot leak into logs.
#[derive(Clone)]
pub struct BackupSettings {
    pub host: String,
    pub port: u16,
    pub name: String,
    pub user: String,
    pub password: String,
}

fn backup_dir() -> PathBuf {
    env::var("BACKUP_DIR")
        .ok()
        .map(|dir| dir.trim().to_owned())
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BACKUP_DIR))
}

/// Runs backups every hour of uptime until the task is stopped.
pub async fn run(settings: BackupSettings) {
    let started = tokio::time::Instant::now();
    let mut schedule = tokio::time::interval_at(started + BACKUP_INTERVAL, BACKUP_INTERVAL);
    schedule.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    info!(
        interval_secs = BACKUP_INTERVAL.as_secs(),
        dir = %backup_dir().display(),
        "automatic database backup scheduled every 1 hour of uptime"
    );
    loop {
        schedule.tick().await;
        if let Err(message) = backup_once(&settings).await {
            error!(error = %message, "automatic database backup failed");
        }
    }
}

/// Writes one `pg_dump` backup and returns the file path.
pub async fn backup_once(settings: &BackupSettings) -> Result<PathBuf, String> {
    let dir = backup_dir();
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("cannot create backup directory {}: {e}", dir.display()))?;
    let stamp = utc_stamp();
    let path = dir.join(format!("wise-crm-{stamp}.dump"));
    let partial = dir.join(format!("wise-crm-{stamp}.dump.partial"));

    let output = tokio::process::Command::new("pg_dump")
        .arg("--format=custom")
        .arg("--no-password")
        .arg("--host")
        .arg(&settings.host)
        .arg("--port")
        .arg(settings.port.to_string())
        .arg("--username")
        .arg(&settings.user)
        .arg("--file")
        .arg(&partial)
        .arg(&settings.name)
        .env("PGPASSWORD", &settings.password)
        .output()
        .await
        .map_err(|e| format!("cannot run pg_dump (is the PostgreSQL client installed?): {e}"))?;

    if !output.status.success() {
        let _ = tokio::fs::remove_file(&partial).await;
        let stderr = String::from_utf8_lossy(&output.stderr);
        let message: String = stderr.trim().chars().take(500).collect();
        return Err(format!("pg_dump exited with {}: {message}", output.status));
    }

    tokio::fs::rename(&partial, &path)
        .await
        .map_err(|e| format!("cannot finish backup file {}: {e}", path.display()))?;
    let size = tokio::fs::metadata(&path).await.map(|m| m.len()).unwrap_or(0);
    if size == 0 {
        warn!(file = %path.display(), "automatic database backup file is empty");
    }
    info!(file = %path.display(), bytes = size, "automatic database backup written");
    Ok(path)
}

/// UTC timestamp for file names: YYYYMMDDTHHMMSSZ.
fn utc_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backups_run_every_hour() {
        assert_eq!(BACKUP_INTERVAL, Duration::from_secs(3600));
    }

    #[test]
    fn utc_stamp_has_file_name_shape() {
        let stamp = utc_stamp();
        assert_eq!(stamp.len(), 16);
        assert!(stamp.ends_with('Z'));
        assert_eq!(&stamp[8..9], "T");
    }
}
