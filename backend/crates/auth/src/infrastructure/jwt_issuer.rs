use rand::RngCore;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::AccessIdentity;
use sha2::{Digest, Sha256};

use crate::application::ports::{AccessTokenClaims, AccessTokenIssuer, RefreshToken, TokenError};

#[derive(Clone)]
pub struct JwtIssuer {
    secret: String,
}

impl JwtIssuer {
    pub fn new(secret: String) -> Self {
        Self { secret }
    }

    /// Checks the staff access token issued by `issue`.
    pub(crate) fn verify_access(&self, token: &str) -> Result<AccessIdentity, TokenError> {
        let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::HS256);
        validation.set_audience(&["staff", "admin"]);
        let data = jsonwebtoken::decode::<JwtClaims>(
            token,
            &jsonwebtoken::DecodingKey::from_secret(self.secret.as_bytes()),
            &validation,
        )
        .map_err(|error| {
            tracing::debug!(%error, "access token rejected");
            TokenError
        })?;
        let staff_id = Uuid::parse_str(&data.claims.sub).map_err(|_| TokenError)?;
        let branch_id = match data.claims.branch_id.as_deref() {
            Some(value) if !value.is_empty() => {
                Some(Uuid::parse_str(value).map_err(|_| TokenError)?)
            }
            _ => None,
        };
        Ok(AccessIdentity {
            staff_id,
            audience: data.claims.aud,
            role: data.claims.role,
            branch_id,
        })
    }
}

impl AccessTokenIssuer for JwtIssuer {
    fn issue(&self, claims: &AccessTokenClaims) -> Result<String, TokenError> {
        let body = JwtBody {
            sub: claims.staff_id.to_string(),
            aud: claims.audience.as_str(),
            email: &claims.email,
            role: &claims.role,
            department_id: claims.department_id.map(|id| id.to_string()),
            branch_id: claims.branch_id.map(|id| id.to_string()),
            iat: claims.issued_at.unix_timestamp(),
            exp: claims.expires_at.unix_timestamp(),
        };
        jsonwebtoken::encode(
            &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256),
            &body,
            &jsonwebtoken::EncodingKey::from_secret(self.secret.as_bytes()),
        )
        .map_err(|error| {
            tracing::error!(%error, "failed to sign access token");
            TokenError
        })
    }

    fn issue_refresh(&self) -> RefreshToken {
        let mut bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        let token = hex_encode(&bytes);
        let hash = hash_refresh_token(&token);
        RefreshToken { token, hash }
    }

    fn hash_refresh(&self, token: &str) -> String {
        hash_refresh_token(token)
    }
}

#[derive(Deserialize)]
struct JwtClaims {
    sub: String,
    aud: String,
    role: String,
    #[serde(default)]
    branch_id: Option<String>,
}

#[derive(Serialize)]
struct JwtBody<'a> {
    sub: String,
    aud: &'a str,
    email: &'a str,
    role: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    department_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    branch_id: Option<String>,
    iat: i64,
    exp: i64,
}

pub(crate) fn hash_refresh_token(token: &str) -> String {
    hex_encode(&Sha256::digest(token.as_bytes()))
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}
