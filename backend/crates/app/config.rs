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
}

#[derive(Deserialize)]
#[allow(dead_code)]
pub struct AppConfig {
    pub name: String,
    #[allow(dead_code)]
    pub env: String,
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

impl Config {
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let path = env::var("APP_CONFIG").unwrap_or_else(|_| "config.toml".into());
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read config file '{path}': {e}"))?;
        let cfg: Config = toml::from_str(&raw)?;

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
        Ok(cfg)
    }
}
