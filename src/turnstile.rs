use std::time::Duration;

use laravel::{
    Result, abort_with,
    config::Env,
    db::sqlx::{self, PgConnection},
};
use reqwest::{Client, redirect::Policy};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use url::Url;

const TEST_SITE_KEY: &str = "1x00000000000000000000AA";
const TEST_SECRET_KEY: &str = "1x0000000000000000000000000000000AA";
const SITEVERIFY: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

pub(crate) struct Turnstile {
    settings: Option<Settings>,
}

struct Settings {
    site_key: String,
    secret: String,
    validation: Validation,
    http: Client,
}

enum Validation {
    Test,
    Production { hostnames: Vec<String> },
}

#[derive(Deserialize)]
struct Verification {
    success: bool,
    hostname: Option<String>,
    action: Option<String>,
}

pub(crate) struct VerifiedToken(Option<[u8; 32]>);

impl Turnstile {
    pub(crate) fn from_env(env: &Env) -> Self {
        let site_key = env
            .get::<String>("TURNSTILE_SITE_KEY")
            .filter(|key| !key.trim().is_empty());
        let secret = env
            .get::<String>("TURNSTILE_SECRET_KEY")
            .filter(|key| !key.trim().is_empty());
        let app_url = env
            .get::<String>("APP_URL")
            .unwrap_or_else(|| "http://localhost:8000".into());
        let hostname = Url::parse(&app_url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned));
        let local = env.get::<String>("APP_ENV").as_deref() != Some("production")
            && matches!(hostname.as_deref(), Some("localhost" | "127.0.0.1"));
        let hostnames: Vec<_> = env
            .get::<String>("TURNSTILE_HOSTNAMES")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|host| !host.is_empty())
            .map(str::to_owned)
            .collect();
        let (site_key, secret, validation) = match (site_key, secret) {
            (None, None) if local => (
                TEST_SITE_KEY.into(),
                TEST_SECRET_KEY.into(),
                Validation::Test,
            ),
            (Some(site_key), Some(secret))
                if local && site_key == TEST_SITE_KEY && secret == TEST_SECRET_KEY =>
            {
                (site_key, secret, Validation::Test)
            }
            (Some(site_key), Some(secret))
                if !hostnames.is_empty() && !is_test_key(&site_key) && !is_test_key(&secret) =>
            {
                (site_key, secret, Validation::Production { hostnames })
            }
            _ => {
                eprintln!(
                    "Turnstile のキーまたはホスト名が未設定・不正のため、ゲストの書き込みを無効にします。"
                );
                return Self { settings: None };
            }
        };
        if matches!(validation, Validation::Test) {
            eprintln!("Turnstile のテスト用キーを使用しています。本番では使用できません。");
        }
        let settings = Client::builder()
            .timeout(Duration::from_secs(4))
            .redirect(Policy::none())
            .build()
            .ok()
            .map(|http| Settings {
                site_key,
                secret,
                validation,
                http,
            });
        Self { settings }
    }

    pub(crate) fn site_key(&self) -> Option<&str> {
        self.settings
            .as_ref()
            .map(|settings| settings.site_key.as_str())
    }

    pub(crate) async fn verify(&self, token: Option<&str>, action: &str) -> Result<VerifiedToken> {
        let settings = self.settings.as_ref().ok_or_else(unavailable)?;
        let token = token
            .filter(|token| !token.is_empty() && token.len() <= 2048)
            .ok_or_else(rejected)?;
        let payload = serde_json::to_vec(&json!({ "secret": settings.secret, "response": token }))
            .map_err(|_| unavailable())?;
        let response = settings
            .http
            .post(SITEVERIFY)
            .header("content-type", "application/json")
            .body(payload)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|_| unavailable())?;
        let data: Verification =
            serde_json::from_slice(&response.bytes().await.map_err(|_| unavailable())?)
                .map_err(|_| unavailable())?;
        verify_result(&data, &settings.validation, action, token)
    }
}

fn is_test_key(key: &str) -> bool {
    key.len() >= 22
        && key.as_bytes().get(1) == Some(&b'x')
        && key.as_bytes()[2..key.len() - 2]
            .iter()
            .all(|byte| *byte == b'0')
}

fn verify_result(
    result: &Verification,
    validation: &Validation,
    action: &str,
    token: &str,
) -> Result<VerifiedToken> {
    if !result.success {
        return Err(rejected());
    }
    match validation {
        Validation::Test if result.hostname.as_deref() == Some("example.com") => {
            Ok(VerifiedToken(None))
        }
        Validation::Production { hostnames }
            if result
                .hostname
                .as_ref()
                .is_some_and(|hostname| hostnames.contains(hostname))
                && result.action.as_deref() == Some(action) =>
        {
            Ok(VerifiedToken(Some(Sha256::digest(token).into())))
        }
        _ => Err(rejected()),
    }
}

impl VerifiedToken {
    pub(crate) async fn claim(&self, db: &mut PgConnection) -> Result<()> {
        let Some(digest) = &self.0 else { return Ok(()) };
        sqlx::query("delete from nabe_twitter.turnstile_claims where created_at < now() - interval '10 minutes'")
            .execute(&mut *db).await?;
        let result = sqlx::query(
            "insert into nabe_twitter.turnstile_claims(token_digest) values ($1) on conflict do nothing",
        )
        .bind(digest.as_slice())
        .execute(db).await?;
        if result.rows_affected() == 0 {
            return Err(rejected());
        }
        Ok(())
    }
}

fn rejected() -> laravel::Error {
    abort_with(
        422,
        "ボット確認が完了していません。もう一度お試しください。",
    )
}

pub(crate) fn unavailable() -> laravel::Error {
    abort_with(
        503,
        "現在ボット確認を利用できません。しばらくしてからお試しください。",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_requires_success_hostname_and_action() {
        let validation = Validation::Production {
            hostnames: vec!["nabe-twitter.vercel.app".into(), "localhost".into()],
        };
        let mut result = Verification {
            success: true,
            hostname: Some("nabe-twitter.vercel.app".into()),
            action: Some("reply".into()),
        };
        assert!(verify_result(&result, &validation, "reply", "token").is_ok());
        assert!(verify_result(&result, &validation, "like", "token").is_err());
        result.hostname = Some("localhost".into());
        assert!(verify_result(&result, &validation, "reply", "token").is_ok());
        result.hostname = Some("example.com".into());
        assert!(verify_result(&result, &validation, "reply", "token").is_err());
        result.hostname = Some("nabe-twitter.vercel.app".into());
        result.success = false;
        assert!(verify_result(&result, &validation, "reply", "token").is_err());
    }

    #[test]
    fn dummy_response_has_no_action_and_the_same_token_can_be_used_in_local_tests() {
        let result: Verification =
            serde_json::from_str(r#"{"success":true,"hostname":"example.com"}"#).unwrap();
        assert!(
            verify_result(&result, &Validation::Test, "reply", "dummy")
                .unwrap()
                .0
                .is_none()
        );
    }

    #[test]
    fn test_keys_do_not_enable_production_writes() {
        let turnstile = Turnstile::from_env(&Env::from_iter([
            ("APP_ENV", "production"),
            ("APP_URL", "https://nabe-twitter.vercel.app"),
            ("TURNSTILE_SITE_KEY", TEST_SITE_KEY),
            ("TURNSTILE_SECRET_KEY", TEST_SECRET_KEY),
            ("TURNSTILE_HOSTNAMES", "nabe-twitter.vercel.app"),
        ]));
        assert!(turnstile.site_key().is_none());
    }

    #[tokio::test]
    async fn duplicate_digest_cannot_be_claimed_when_database_is_available() {
        let Ok(url) = std::env::var("DISCUSSION_TEST_DATABASE_URL") else {
            return;
        };
        let db = sqlx::PgPool::connect(&url).await.unwrap();
        let mut tx = db.begin().await.unwrap();
        let token = VerifiedToken(Some(Sha256::digest(uuid::Uuid::new_v4().as_bytes()).into()));
        token.claim(&mut tx).await.unwrap();
        assert!(token.claim(&mut tx).await.is_err());
        tx.rollback().await.unwrap();
    }
}
