use crate::origin::{self, LocalHosts, PathRule, SchemeRule, UrlRules, UsernameRule};
use laravel::axum::Json;
use laravel::{
    Result, abort, abort_with,
    auth::{Auth, Authenticatable, UserProvider},
    config::Env,
    container::Inject,
    db::{
        self,
        sqlx::{self, Acquire, Postgres, types::Json as DbJson},
    },
    hash::PasswordHash,
    http::{NoContent, Request},
    inertia::{Inertia, Page, props},
    session::Session,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use url::Url;
use uuid::Uuid;
use webauthn_rs::prelude::*;

use crate::monitoring::{log_cause, logged};

#[derive(Clone)]
pub(crate) struct Owner(Uuid);

impl Authenticatable for Owner {
    type Id = Uuid;

    fn auth_id(&self) -> Uuid {
        self.0
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        None
    }

    fn remember_token(&self) -> Option<&str> {
        None
    }
}

pub(crate) struct Owners;

impl UserProvider for Owners {
    type User = Owner;

    async fn find(&self, id: &Uuid) -> Result<Option<Owner>> {
        let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
        let owner = sqlx::query_scalar("select id from nabe_twitter.owner where id = $1")
            .bind(id)
            .fetch_optional(&mut *db)
            .await?;
        Ok(owner.map(Owner))
    }

    async fn find_for_login(&self, _: &str) -> Result<Option<Owner>> {
        Ok(None)
    }

    async fn update_password(&self, _: &Owner, _: &PasswordHash) -> Result<()> {
        Err(abort(405))
    }

    async fn update_remember_token(&self, _: &Owner, _: &str) -> Result<()> {
        Ok(())
    }
}

pub(crate) struct Passkeys {
    verifier: Webauthn,
    setup_token_digest: Option<[u8; 32]>,
}

impl Passkeys {
    pub(crate) fn from_env(env: &Env) -> Result<Self> {
        let origin = env
            .get::<String>("APP_URL")
            .unwrap_or_else(|| "http://localhost:8000".into());
        let origin = Url::parse(&origin)
            .map_err(logged("APP_URL を URL として解釈できません", bad_origin))?;
        let host = origin.domain().ok_or_else(bad_origin)?;
        let rules = UrlRules {
            scheme: SchemeRule::HttpsOrLocalHttp(LocalHosts::Localhost),
            path: PathRule::Root,
            username: UsernameRule::Forbidden,
        };
        if !origin::conforms(&origin, &rules) {
            return Err(bad_origin());
        }
        let verifier = WebauthnBuilder::new(host, &origin)
            .and_then(|builder| builder.rp_name("nabe-twitter").build())
            .map_err(logged("WebAuthn の初期化に失敗", bad_origin))?;
        let setup_token_digest = env
            .get::<String>("OWNER_SETUP_TOKEN")
            .filter(|token| !token.is_empty())
            .map(|token| Sha256::digest(token.as_bytes()).into());
        Ok(Self {
            verifier,
            setup_token_digest,
        })
    }

    fn check_setup_token(&self, token: &str) -> Result<()> {
        let digest: [u8; 32] = Sha256::digest(token.as_bytes()).into();
        match &self.setup_token_digest {
            Some(expected) if bool::from(expected.ct_eq(&digest)) => Ok(()),
            _ => Err(abort_with(
                403,
                "セットアップトークンが正しくないか、初回設定が無効です。",
            )),
        }
    }
}

fn bad_origin() -> laravel::Error {
    abort_with(
        500,
        "APP_URL にアプリの HTTPS オリジンを設定してください。ローカルでは http://localhost:8000 を使ってください。",
    )
}

const SETUP: &str = "setup";
const SIGN_IN: &str = "sign_in";

#[derive(Serialize, Deserialize)]
struct RegistrationState {
    id: Uuid,
    registration: PasskeyRegistration,
}

async fn save_challenge(session: &Session, ceremony: &str, state: impl Serialize) -> Result<Uuid> {
    let id = Uuid::new_v4();
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    sqlx::query("delete from nabe_twitter.passkey_challenges where expires_at <= now()")
        .execute(&mut *db)
        .await?;
    sqlx::query(
        "insert into nabe_twitter.passkey_challenges(id, session_id, ceremony, state) values ($1, $2, $3, $4)
         on conflict (session_id, ceremony) do update set id = excluded.id, state = excluded.state, expires_at = excluded.expires_at",
    )
        .bind(id).bind(session.id()).bind(ceremony).bind(DbJson(state))
        .execute(&mut *db).await?;
    Ok(id)
}

async fn consume_challenge<T: DeserializeOwned + Send + Unpin + 'static>(
    session: &Session,
    ceremony: &str,
    id: Uuid,
) -> Result<T> {
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let result: Option<DbJson<T>> = sqlx::query_scalar(
        "delete from nabe_twitter.passkey_challenges
         where id = $1 and session_id = $2 and ceremony = $3 and expires_at > now()
         returning state",
    )
    .bind(id)
    .bind(session.id())
    .bind(ceremony)
    .fetch_optional(&mut *db)
    .await?;
    result.map(|DbJson(state)| state).ok_or_else(|| {
        abort_with(
            400,
            "パスキーのリクエストが期限切れか、すでに使用されています。もう一度お試しください。",
        )
    })
}

pub(crate) async fn enrolled() -> Result<bool> {
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    Ok(
        sqlx::query_scalar("select exists(select 1 from nabe_twitter.owner)")
            .fetch_one(&mut *db)
            .await?,
    )
}

#[derive(Deserialize)]
struct SetupToken {
    token: String,
}

pub(crate) async fn login(auth: Auth<Owner>, inertia: Inertia) -> Result<Page> {
    let owner = auth.user().await?.is_some();
    let enrolled = owner || enrolled().await?;
    Ok(inertia.render("Login", props! { "enrolled" => enrolled, "owner" => owner }))
}

#[derive(Serialize)]
pub(crate) struct Options<T> {
    id: Uuid,
    options: T,
}

#[derive(Deserialize)]
struct Finish<T> {
    id: Uuid,
    credential: T,
}

pub(crate) async fn start_setup(
    passkeys: Inject<Passkeys>,
    request: Request,
) -> Result<Json<Options<CreationChallengeResponse>>> {
    if enrolled().await? {
        return Err(abort_with(409, "投稿者の初回設定はすでに完了しています。"));
    }
    let body: SetupToken = json_body(&request)?;
    passkeys.check_setup_token(&body.token)?;
    let owner_id = Uuid::new_v4();
    let (options, registration) = passkeys
        .verifier
        .start_passkey_registration(
            owner_id,
            crate::OWNER_HANDLE.trim_start_matches('@'),
            crate::OWNER_NAME,
            None,
        )
        .map_err(logged("パスキー登録の開始に失敗", || {
            abort_with(500, "パスキーの登録を開始できませんでした。")
        }))?;
    let id = save_challenge(
        request.session()?,
        SETUP,
        RegistrationState {
            id: owner_id,
            registration,
        },
    )
    .await?;
    Ok(Json(Options { id, options }))
}

pub(crate) async fn finish_setup(
    passkeys: Inject<Passkeys>,
    auth: Auth<Owner>,
    request: Request,
) -> Result<NoContent> {
    let Finish { id, credential } = json_body::<Finish<RegisterPublicKeyCredential>>(&request)?;
    let state: RegistrationState = consume_challenge(request.session()?, SETUP, id).await?;
    let credential = passkeys
        .verifier
        .finish_passkey_registration(&credential, &state.registration)
        .map_err(logged("パスキー登録の検証に失敗", || {
            abort_with(400, "新しいパスキーを確認できませんでした。")
        }))?;
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let inserted = sqlx::query(
        "insert into nabe_twitter.owner(id, passkey) values ($1, $2) on conflict (singleton) do nothing",
    )
        .bind(state.id).bind(DbJson(credential)).execute(&mut *db).await?;
    if inserted.rows_affected() != 1 {
        return Err(abort_with(409, "投稿者の初回設定はすでに完了しています。"));
    }
    drop(db);
    auth.login(&Owner(state.id)).await?;
    Ok(NoContent)
}

pub(crate) async fn start_sign_in(
    passkeys: Inject<Passkeys>,
    request: Request,
) -> Result<Json<Options<RequestChallengeResponse>>> {
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let credential: Option<DbJson<Passkey>> =
        sqlx::query_scalar("select passkey from nabe_twitter.owner")
            .fetch_optional(&mut *db)
            .await?;
    drop(db);
    let DbJson(credential) =
        credential.ok_or_else(|| abort_with(409, "投稿者のパスキーが未登録です。"))?;
    let (options, state) = passkeys
        .verifier
        .start_passkey_authentication(&[credential])
        .map_err(logged("パスキー認証の開始に失敗", || {
            abort_with(500, "パスキーでのログインを開始できませんでした。")
        }))?;
    let id = save_challenge(request.session()?, SIGN_IN, state).await?;
    Ok(Json(Options { id, options }))
}

pub(crate) async fn finish_sign_in(
    passkeys: Inject<Passkeys>,
    auth: Auth<Owner>,
    request: Request,
) -> Result<NoContent> {
    let Finish { id, credential } = json_body::<Finish<PublicKeyCredential>>(&request)?;
    let state: PasskeyAuthentication = consume_challenge(request.session()?, SIGN_IN, id).await?;
    let result = passkeys
        .verifier
        .finish_passkey_authentication(&credential, &state)
        .map_err(logged("パスキー認証の検証に失敗", || {
            abort_with(401, "パスキーを確認できませんでした。")
        }))?;
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let mut tx = db.begin().await?;
    let owner: Option<(Uuid, DbJson<Passkey>)> =
        sqlx::query_as("select id, passkey from nabe_twitter.owner for update")
            .fetch_optional(&mut *tx)
            .await?;
    let (id, DbJson(mut passkey)) = owner.ok_or_else(|| abort(401))?;
    let changed = passkey
        .update_credential(&result)
        .ok_or_else(|| abort(401))?;
    if changed {
        sqlx::query("update nabe_twitter.owner set passkey = $1 where id = $2")
            .bind(DbJson(passkey))
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    drop(db);
    auth.login(&Owner(id)).await?;
    Ok(NoContent)
}

pub(crate) async fn sign_out(auth: Auth<Owner>) -> Result<NoContent> {
    auth.logout().await?;
    Ok(NoContent)
}

fn json_body<T: DeserializeOwned>(request: &Request) -> Result<T> {
    serde_json::from_slice(request.content().map(AsRef::as_ref).unwrap_or_default()).map_err(
        |error: serde_json::Error| {
            // 本文にはセットアップトークンが含まれ得るため、値を含むメッセージは残さない。
            log_cause(
                "パスキーのリクエスト本文を JSON として解釈できません",
                format_args!(
                    "{:?} (line {}, column {})",
                    error.classify(),
                    error.line(),
                    error.column()
                ),
            );
            abort_with(400, "パスキーのリクエストが正しくありません。")
        },
    )
}
