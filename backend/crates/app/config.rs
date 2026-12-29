use serde::Deserialize;
use std::{env, fs};

#[derive(Deserialize)]
#[allow(dead_code)]
pub struct Config {
    pub app: AppConfig,
    pub server: ServerConfig,
    pub auth: AuthConfig,
    pub database: DatabaseConfig,
    pub redis: RedisConfig,
    /// Mailtrap settings. Optional so the API, migrate and seed still start
    /// without a [mail] section; only the mail worker requires it.
    #[serde(default)]
    pub mail: Option<MailConfig>,
    /// Optional Stripe settings for online client portal payments.
    #[serde(default)]
    pub stripe: Option<StripeConfig>,
    /// Optional local file storage settings for client document uploads.
    #[serde(default)]
    pub storage: Option<StorageConfig>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
pub struct AppConfig {
    pub name: String,
    #[allow(dead_code)]
    pub env: String,
    /// Public address of the CRM, used for links inside emails. Never built from request headers.
    #[serde(default = "default_public_base_url")]
    pub public_base_url: String,
}

fn default_public_base_url() -> String {
    "http://localhost:8080".to_owned()
}

#[derive(Deserialize)]
#[allow(dead_code)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

// No `Debug` derives on the secret-holding structs, so they can't leak into logs.
#[derive(Deserialize)]
pub struct AuthConfig {
    #[allow(dead_code)]
    pub jwt_secret: String,
}

#[derive(Deserialize)]
pub struct DatabaseConfig {
    pub host: String,
    pub port: u16,
    pub name: String,
    pub user: String,
    pub password: String,
}

#[derive(Deserialize)]
#[allow(dead_code)]
pub struct RedisConfig {
    pub host: String,
    pub port: u16,
    pub password: String,
}

/// Mailtrap SMTP settings from [mail]. Deliberately has no `Debug` derive so
/// `smtp_password` can never leak into logs or error output.
///
/// Old HTTP API keys (`mode`, `api_token`, `sandbox_inbox_id`) are ignored if
/// they are still present, so an older config file still parses.
#[derive(Deserialize)]
#[allow(dead_code)]
pub struct MailConfig {
    /// SMTP server, for example "sandbox.smtp.mailtrap.io".
    #[serde(default)]
    pub smtp_host: String,
    /// 465 uses implicit TLS; every other port uses STARTTLS. Mailtrap: 25, 465, 587, 2525.
    #[serde(default = "default_smtp_port")]
    pub smtp_port: u16,
    #[serde(default)]
    pub smtp_username: String,
    #[serde(default)]
    pub smtp_password: String,
    pub from_email: String,
    #[serde(default = "default_from_name")]
    pub from_name: String,
}

/// Optional Stripe settings from [stripe]. Deliberately has no `Debug` derive.
#[derive(Deserialize, Default)]
#[allow(dead_code)]
pub struct StripeConfig {
    #[serde(default)]
    pub secret_key: Option<String>,
    #[serde(default)]
    pub publishable_key: Option<String>,
    #[serde(default)]
    pub webhook_secret: Option<String>,
    #[serde(default)]
    pub success_url: Option<String>,
    #[serde(default)]
    pub cancel_url: Option<String>,
}

/// Optional local document upload directory from [storage].
#[derive(Deserialize, Default)]
#[allow(dead_code)]
pub struct StorageConfig {
    #[serde(default)]
    pub upload_dir: Option<String>,
}

fn default_smtp_port() -> u16 {
    2525
}

fn default_from_name() -> String {
    "Wise Workspace".to_owned()
}

#[allow(dead_code)] // used by the worker binary only
impl MailConfig {
    /// True when the SMTP host is a Mailtrap Email Sandbox host (catches mail, never delivers).
    pub fn is_sandbox_host(&self) -> bool {
        self.smtp_host.to_ascii_lowercase().contains("sandbox")
    }

    /// True when port 465 is used, which means implicit TLS (SMTPS).
    pub fn uses_implicit_tls(&self) -> bool {
        self.smtp_port == 465
    }
}

/// Fail closed unless [app] AppKey is a non-empty string other than the example placeholder.
/// The error deliberately does not include the configured value.
fn check_app_key(raw: &str) -> Result<(), Box<dyn std::error::Error>> {
    // Preserve the normal parser error for invalid TOML.
    let Ok(table) = toml::from_str::<toml::Table>(raw) else {
        return Ok(());
    };
    let key = table
        .get("app")
        .and_then(|app| app.get("AppKey"))
        .and_then(toml::Value::as_str)
        .unwrap_or("")
        .trim();
    if key.is_empty() || key.starts_with("CHANGE_ME") {
        return Err(
            "app.AppKey is required: set AppKey under [app] to a non-empty string other than CHANGE_ME"
                .into(),
        );
    }
    Ok(())
}

impl Config {
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let path = env::var("APP_CONFIG").unwrap_or_else(|_| "config.toml".into());
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read config file '{path}': {e}"))?;
        check_app_key(&raw)?;
        let mut cfg: Config = toml::from_str(&raw)?;

        let secrets = [
            ("auth.jwt_secret", &cfg.auth.jwt_secret, 32),
            ("database.password", &cfg.database.password, 16),
            ("redis.password", &cfg.redis.password, 16),
        ];
        for (name, value, min_len) in secrets {
            if value.len() < min_len || value.starts_with("CHANGE_ME") {
                return Err(
                    format!("{name} must be a real random string ({min_len}+ chars)").into(),
                );
            }
        }

        cfg.app.env = cfg.app.env.trim().to_owned();
        cfg.app.public_base_url = cfg
            .app
            .public_base_url
            .trim()
            .trim_end_matches('/')
            .to_owned();
        if cfg.app.public_base_url.is_empty() {
            cfg.app.public_base_url = default_public_base_url();
        }
        if !(cfg.app.public_base_url.starts_with("http://")
            || cfg.app.public_base_url.starts_with("https://"))
        {
            return Err("app.public_base_url must start with http:// or https://".into());
        }

        if let Some(mail) = cfg.mail.as_mut() {
            mail.smtp_host = mail.smtp_host.trim().to_owned();
            mail.smtp_username = mail.smtp_username.trim().to_owned();
            mail.smtp_password = mail.smtp_password.trim().to_owned();
            mail.from_email = mail.from_email.trim().to_owned();
            mail.from_name = mail.from_name.trim().to_owned();

            if mail.smtp_host.is_empty() {
                return Err(
                    "mail.smtp_host is required (for example \"sandbox.smtp.mailtrap.io\")".into(),
                );
            }
            if mail
                .smtp_host
                .chars()
                .any(|c: char| c.is_whitespace() || c.is_control() || "/:@".contains(c))
            {
                return Err("mail.smtp_host must be a host name without a scheme or port".into());
            }
            if mail.smtp_port == 0 {
                return Err(
                    "mail.smtp_port must be a valid port (Mailtrap: 25, 465, 587 or 2525)".into(),
                );
            }
            if mail.smtp_username.is_empty() || mail.smtp_username.starts_with("CHANGE_ME") {
                return Err("mail.smtp_username is required".into());
            }
            if mail.smtp_password.is_empty() || mail.smtp_password.starts_with("CHANGE_ME") {
                return Err("mail.smtp_password must be a real Mailtrap SMTP password".into());
            }
            // Safety guard: outside production only the Mailtrap sandbox may be used,
            // so test mail can never reach real clients.
            if !mail.is_sandbox_host() && cfg.app.env != "production" {
                return Err(format!(
                    "mail.smtp_host '{}' is not a Mailtrap sandbox host; non-sandbox SMTP is only allowed when app.env = \"production\" (use \"sandbox.smtp.mailtrap.io\" elsewhere)",
                    mail.smtp_host
                )
                .into());
            }
            if !is_simple_email(&mail.from_email) {
                return Err("mail.from_email must be a valid email address".into());
            }
            if cfg.app.env == "production" && !cfg.app.public_base_url.starts_with("https://") {
                return Err(
                    "app.public_base_url must start with https:// when app.env = \"production\""
                        .into(),
                );
            }
        }
        Ok(cfg)
    }

    /// Mail settings for the worker. Fails when [mail] is missing.
    #[allow(dead_code)] // used by the worker binary only
    pub fn require_mail(&self) -> Result<&MailConfig, Box<dyn std::error::Error>> {
        self.mail.as_ref().ok_or_else(|| {
            "missing [mail] section in config.toml (smtp_host, smtp_port, smtp_username, smtp_password, from_email, from_name)"
                .into()
        })
    }

    #[allow(dead_code)]
    pub fn upload_dir(&self) -> String {
        self.storage
            .as_ref()
            .and_then(|s| s.upload_dir.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| "/tmp/wise-uploads".to_owned())
    }
}

/// Basic single-address check: one "@", a dot in the domain, no spaces or header separators.
pub fn is_simple_email(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || value.len() > 254 {
        return false;
    }
    if value
        .chars()
        .any(|c: char| c.is_whitespace() || c.is_control() || "<>,;:\"()[]".contains(c))
    {
        return false;
    }
    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
}

#[cfg(test)]
mod app_key_tests {
    use super::check_app_key;

    #[test]
    fn app_key_is_required() {
        for raw in [
            "[app]\nname = \"Wise CRM\"\n",
            "[app]\nAppKey = \"\"\n",
            "[app]\nAppKey = \"   \"\n",
            "[app]\nAppKey = \"CHANGE_ME\"\n",
            "[app]\nAppKey = \" CHANGE_ME \"\n",
            "[app]\nAppKey = 123\n",
            "[auth]\nAppKey = \"fake-test-key\"\n",
        ] {
            assert!(check_app_key(raw).is_err());
        }
        assert!(check_app_key("[app]\nAppKey = \"fake-test-key\"\n").is_ok());
    }
}
