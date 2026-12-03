use crate::{
    passkeys::Owner,
    posts,
    storage::Images,
    turnstile::{self, Turnstile, VerifiedToken},
};
use laravel::{
    Result, abort, abort_with,
    auth::{Auth, Authenticatable, Authenticated},
    axum::{
        Json,
        extract::{Path, Query},
        http::Method,
    },
    container::Inject,
    cookie::{Cookie, SameSite},
    db::{
        self,
        sqlx::{self, Acquire, PgConnection, Postgres, Row, postgres::PgRow},
    },
    http::{NoContent, Request, Response},
    inertia::{Inertia, Page, props},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const BROWSER_KEY: &str = "discussion.browser_key";
const GUEST_VERIFIED: &str = "discussion.verified";
const GUEST_COOKIE: &str = "nabe_twitter_browser";
const PAGE_SIZE: i64 = 20;

fn verified_browser(request: &Request) -> Option<Uuid> {
    request
        .cookie(GUEST_COOKIE)
        .and_then(|key| key.parse().ok())
        .or_else(|| {
            let session = request.session().ok()?;
            if session.get::<bool>(GUEST_VERIFIED)? {
                session.get(BROWSER_KEY)
            } else {
                None
            }
        })
}

pub(crate) fn guest_verified(request: &Request) -> bool {
    verified_browser(request).is_some()
}

pub(crate) struct Viewer {
    pub(crate) owner: bool,
    key: Uuid,
    guest_verified: bool,
}

impl Viewer {
    pub(crate) async fn resolve(auth: &Auth<Owner>, request: &Request) -> Result<Self> {
        let session = request.session()?;
        let owner = auth.user().await?;
        let remembered = verified_browser(request);
        let key = match &owner {
            Some(owner) => owner.auth_id(),
            None => remembered.unwrap_or_else(|| {
                let mut digest = Sha256::new();
                digest.update(b"nabe-twitter:guest-browser:");
                digest.update(session.id());
                let digest = digest.finalize();
                Uuid::from_bytes(digest[..16].try_into().expect("16-byte prefix"))
            }),
        };
        Ok(Self {
            owner: owner.is_some(),
            key,
            guest_verified: remembered.is_some(),
        })
    }

    fn remember_guest(&self, response: Response, verified: bool) -> Response {
        if self.owner || !(verified || self.guest_verified) {
            return response;
        }
        response.with_cookie(
            Cookie::new(GUEST_COOKIE, self.key.to_string())
                .forever()
                .path("/")
                .secure(true)
                .http_only(true)
                .same_site(SameSite::Lax),
        )
    }

    async fn proof(
        &self,
        turnstile: &Turnstile,
        token: Option<&str>,
        action: &str,
    ) -> Result<Option<VerifiedToken>> {
        if self.owner {
            return Ok(None);
        }
        if turnstile.site_key().is_none() {
            return Err(turnstile::unavailable());
        }
        if action == "like" && self.guest_verified {
            return Ok(None);
        }
        turnstile.verify(token, action).await.map(Some)
    }
}

#[derive(Serialize, Default)]
pub(crate) struct Activity {
    likes: i64,
    replies: i64,
    liked: bool,
    liked_by_owner: bool,
}

type ActivityRow = (Uuid, i64, i64, bool, bool);

fn activities(rows: Vec<ActivityRow>) -> std::collections::HashMap<Uuid, Activity> {
    rows.into_iter()
        .map(|(id, likes, replies, liked, liked_by_owner)| {
            (
                id,
                Activity {
                    likes,
                    replies,
                    liked,
                    liked_by_owner,
                },
            )
        })
        .collect()
}

pub(crate) async fn decorate_posts(
    db: &mut PgConnection,
    posts: &mut [posts::Post],
    viewer: &Viewer,
) -> Result<()> {
    let mut activity = post_activity(
        db,
        &posts.iter().map(|post| post.id).collect::<Vec<_>>(),
        viewer.key,
    )
    .await?;
    for post in posts {
        post.activity = activity.remove(&post.id).unwrap_or_default();
    }
    Ok(())
}

async fn post_activity(
    db: &mut PgConnection,
    ids: &[Uuid],
    viewer: Uuid,
) -> Result<std::collections::HashMap<Uuid, Activity>> {
    if ids.is_empty() {
        return Ok(Default::default());
    }
    let rows = sqlx::query_as::<_, ActivityRow>(
        "select ids.id, coalesce(likes.total, 0), coalesce(replies.total, 0),
                coalesce(likes.liked, false), coalesce(likes.owner, false)
         from unnest($1::uuid[]) ids(id)
         left join (
            select post_id, count(*) total, bool_or(browser_key = $2) liked, bool_or(liked_by_owner) owner
            from nabe_twitter.post_likes where post_id = any($1) group by post_id
         ) likes on likes.post_id = ids.id
         left join (
            select post_id, count(*) total from nabe_twitter.post_replies
            where post_id = any($1) and hidden_at is null group by post_id
         ) replies on replies.post_id = ids.id",
    ).bind(ids).bind(viewer).fetch_all(db).await?;
    Ok(activities(rows))
}

#[derive(Deserialize)]
pub(crate) struct ReplyQuery {
    after: Option<Uuid>,
}

#[derive(Serialize)]
struct ReplyRow {
    id: Uuid,
    post_id: Uuid,
    parent_reply_id: Option<Uuid>,
    author_kind: String,
    display_name: Option<String>,
    body: String,
    created_at: String,
}

impl sqlx::FromRow<'_, PgRow> for ReplyRow {
    fn from_row(row: &PgRow) -> std::result::Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            post_id: row.try_get("post_id")?,
            parent_reply_id: row.try_get("parent_reply_id")?,
            author_kind: row.try_get("author_kind")?,
            display_name: row.try_get("display_name")?,
            body: row.try_get("body")?,
            created_at: row.try_get("created_at")?,
        })
    }
}

#[derive(Serialize)]
struct Reply {
    #[serde(flatten)]
    row: ReplyRow,
    activity: Activity,
}

impl sqlx::FromRow<'_, PgRow> for Reply {
    fn from_row(row: &PgRow) -> std::result::Result<Self, sqlx::Error> {
        Ok(Self {
            activity: Activity {
                likes: row.try_get("likes")?,
                replies: row.try_get("replies")?,
                liked: row.try_get("liked")?,
                liked_by_owner: row.try_get("liked_by_owner")?,
            },
            row: ReplyRow::from_row(row)?,
        })
    }
}

// 返信の一覧といいね・子返信の集計を1往復で取得する。DB との往復回数がそのまま応答時間になるため。
// `$replies` は `ReplyRow` の列を返す select、`$viewer` は閲覧者の browser_key のプレースホルダ。
macro_rules! decorated_replies {
    ($replies:literal, $viewer:literal, $order:literal) => {
        concat!(
            "select reply.*, likes.total likes, children.total replies,
                    coalesce(likes.liked, false) liked, coalesce(likes.owner, false) liked_by_owner
             from (",
            $replies,
            ") reply
             cross join lateral (
                select count(*) total, bool_or(browser_key = ",
            $viewer,
            ") liked, bool_or(liked_by_owner) owner
                from nabe_twitter.reply_likes where reply_id = reply.id
             ) likes
             cross join lateral (
                select count(*) total from nabe_twitter.post_replies
                where parent_reply_id = reply.id and hidden_at is null
             ) children
             order by ",
            $order
        )
    };
}

#[derive(Serialize)]
pub(crate) struct ReplyPage {
    items: Vec<Reply>,
    next: Option<Uuid>,
}

impl ReplyPage {
    async fn load(
        db: &mut PgConnection,
        post: Uuid,
        parent: Option<Uuid>,
        after: Option<Uuid>,
        viewer: Uuid,
    ) -> Result<Self> {
        // 固定幅の ISO 文字列なので、`created_at` の文字列順は時刻順と一致する。
        let mut items = sqlx::query_as::<_, Reply>(decorated_replies!(
            r#"select id, post_id, parent_reply_id, author_kind, display_name, body,
                      to_char(created_at at time zone 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') created_at
               from nabe_twitter.post_replies
               where post_id = $1 and parent_reply_id is not distinct from $2 and hidden_at is null
                 and ($3::uuid is null or (created_at, id) > (
                    select created_at, id from nabe_twitter.post_replies
                    where id = $3 and post_id = $1 and parent_reply_id is not distinct from $2
                 ))
               order by created_at, id limit $4"#,
            "$5",
            "reply.created_at, reply.id"
        ))
        .bind(post).bind(parent).bind(after).bind(PAGE_SIZE + 1).bind(viewer).fetch_all(db).await?;
        let next = (items.len() > PAGE_SIZE as usize).then(|| items[PAGE_SIZE as usize - 1].row.id);
        items.truncate(PAGE_SIZE as usize);
        Ok(Self { items, next })
    }
}

pub(crate) async fn post_detail(
    db: &mut PgConnection,
    post: &mut posts::Post,
    query: ReplyQuery,
    viewer: &Viewer,
) -> Result<ReplyPage> {
    post.activity = post_activity(db, &[post.id], viewer.key)
        .await?
        .remove(&post.id)
        .unwrap_or_default();
    ReplyPage::load(db, post.id, None, query.after, viewer.key).await
}

pub(crate) async fn reply_detail(
    Path(id): Path<String>,
    Query(query): Query<ReplyQuery>,
    auth: Auth<Owner>,
    images: Inject<Images>,
    inertia: Inertia,
    request: Request,
) -> Result<Page> {
    let id = parse_id(&id)?;
    let viewer = Viewer::resolve(&auth, &request).await?;
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let mut ancestors = sqlx::query_as::<_, Reply>(decorated_replies!(
        r#"with recursive ancestors as (
               select *, 0 depth from nabe_twitter.post_replies where id = $1 and hidden_at is null
               union all
               select parent.*, child.depth + 1 from nabe_twitter.post_replies parent
               join ancestors child on parent.id = child.parent_reply_id
           )
           select id, post_id, parent_reply_id, author_kind, display_name, body,
                  to_char(created_at at time zone 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') created_at, depth
           from ancestors where not exists (select 1 from ancestors where hidden_at is not null)"#,
        "$2",
        "reply.depth desc"
    ))
    .bind(id)
    .bind(viewer.key)
    .fetch_all(&mut *db)
    .await?;
    let post_id = ancestors.last().ok_or_else(|| abort(404))?.row.post_id;
    let mut post = posts::load(&mut db, post_id, &images).await?;
    post.activity = post_activity(&mut db, &[post_id], viewer.key)
        .await?
        .remove(&post_id)
        .unwrap_or_default();
    let reply = ancestors.pop().ok_or_else(|| abort(404))?;
    let replies = ReplyPage::load(&mut db, post_id, Some(id), query.after, viewer.key).await?;
    Ok(inertia.render("Reply", props! {
        "post" => post, "ancestors" => ancestors, "reply" => reply, "replies" => replies, "owner" => viewer.owner
    }))
}

#[derive(Clone, Copy)]
enum Target {
    Post,
    Reply,
}

impl Target {
    async fn check(self, db: &mut PgConnection, id: Uuid) -> Result<()> {
        let sql = match self {
            Self::Post => "select id from nabe_twitter.posts where id = $1 for key share",
            Self::Reply => {
                "select id from nabe_twitter.post_replies where id = $1 and hidden_at is null for update"
            }
        };
        sqlx::query_scalar::<_, Uuid>(sql)
            .bind(id)
            .fetch_optional(db)
            .await?
            .ok_or_else(|| abort(404))?;
        Ok(())
    }

    async fn set_like(
        self,
        db: &mut PgConnection,
        id: Uuid,
        viewer: Uuid,
        owner: bool,
        like: bool,
    ) -> Result<()> {
        match (self, like) {
            (Self::Post, true) | (Self::Reply, true) => {
                let sql = match self {
                    Self::Post => {
                        "insert into nabe_twitter.post_likes(post_id, browser_key, liked_by_owner) values ($1, $2, $3) on conflict do nothing"
                    }
                    Self::Reply => {
                        "insert into nabe_twitter.reply_likes(reply_id, browser_key, liked_by_owner) values ($1, $2, $3) on conflict do nothing"
                    }
                };
                sqlx::query(sql)
                    .bind(id)
                    .bind(viewer)
                    .bind(owner)
                    .execute(db)
                    .await?;
            }
            (Self::Post, false) | (Self::Reply, false) => {
                let sql = match self {
                    Self::Post => {
                        "delete from nabe_twitter.post_likes where post_id = $1 and browser_key = $2"
                    }
                    Self::Reply => {
                        "delete from nabe_twitter.reply_likes where reply_id = $1 and browser_key = $2"
                    }
                };
                sqlx::query(sql).bind(id).bind(viewer).execute(db).await?;
            }
        }
        Ok(())
    }
}

#[derive(Default, Deserialize)]
struct LikeInput {
    token: Option<String>,
}

pub(crate) async fn post_like(
    Path(id): Path<String>,
    auth: Auth<Owner>,
    turnstile: Inject<Turnstile>,
    request: Request,
) -> Result<Response> {
    set_like(Target::Post, parse_id(&id)?, auth, &turnstile, request).await
}

pub(crate) async fn reply_like(
    Path(id): Path<String>,
    auth: Auth<Owner>,
    turnstile: Inject<Turnstile>,
    request: Request,
) -> Result<Response> {
    set_like(Target::Reply, parse_id(&id)?, auth, &turnstile, request).await
}

async fn set_like(
    target: Target,
    id: Uuid,
    auth: Auth<Owner>,
    turnstile: &Turnstile,
    request: Request,
) -> Result<Response> {
    let input: LikeInput = if request.content().is_none_or(|bytes| bytes.is_empty()) {
        LikeInput::default()
    } else {
        json_body(&request)?
    };
    let viewer = Viewer::resolve(&auth, &request).await?;
    let proof = viewer
        .proof(turnstile, input.token.as_deref(), "like")
        .await?;
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let mut tx = db.begin().await?;
    target.check(&mut tx, id).await?;
    if let Some(proof) = &proof {
        proof.claim(&mut tx).await?;
    }
    target
        .set_like(
            &mut tx,
            id,
            viewer.key,
            viewer.owner,
            *request.method() == Method::PUT,
        )
        .await?;
    tx.commit().await?;
    Ok(viewer.remember_guest(Response::new(NoContent), proof.is_some()))
}

#[derive(Deserialize)]
struct NewReply {
    parent_reply_id: Option<Uuid>,
    display_name: Option<String>,
    body: String,
    token: Option<String>,
}

fn reply_text(input: &NewReply, owner: bool) -> Result<(&str, Option<&str>)> {
    let body = input.body.trim();
    if body.is_empty() || body.contains('\0') || body.chars().count() > 280 {
        return Err(abort_with(
            422,
            "返信本文は1文字以上280文字以内で入力してください。",
        ));
    }
    let name = (!owner)
        .then(|| input.display_name.as_deref())
        .flatten()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if name.is_some_and(|name| name.contains('\0') || name.chars().count() > 30) {
        return Err(abort_with(422, "表示名は30文字以内で入力してください。"));
    }
    Ok((body, name))
}

#[derive(Serialize)]
struct CreatedReply {
    id: Uuid,
}

pub(crate) async fn create_reply(
    Path(id): Path<String>,
    auth: Auth<Owner>,
    turnstile: Inject<Turnstile>,
    request: Request,
) -> Result<Response> {
    let post = parse_id(&id)?;
    let input: NewReply = json_body(&request)?;
    let viewer = Viewer::resolve(&auth, &request).await?;
    let (body, name) = reply_text(&input, viewer.owner)?;
    let proof = viewer
        .proof(&turnstile, input.token.as_deref(), "reply")
        .await?;
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let mut tx = db.begin().await?;
    lock_post(&mut tx, post).await?;
    if let Some(parent) = input.parent_reply_id {
        sqlx::query_scalar::<_, Uuid>(
            "select id from nabe_twitter.post_replies where id = $1 and post_id = $2 and hidden_at is null",
        ).bind(parent).bind(post).fetch_optional(&mut *tx).await?.ok_or_else(|| abort(404))?;
    }
    let browser = (!viewer.owner).then_some(viewer.key);
    if let Some(browser) = browser {
        sqlx::query("select pg_advisory_xact_lock(hashtextextended($1::uuid::text, 0))")
            .bind(browser)
            .execute(&mut *tx)
            .await?;
        let limited = sqlx::query_scalar::<_, bool>(
            "select count(*) >= 20 or coalesce(bool_or(created_at > now() - interval '1 minute'), false)
             from nabe_twitter.post_replies where browser_key = $1 and created_at > now() - interval '1 day'",
        ).bind(browser).fetch_one(&mut *tx).await?;
        if limited {
            return Err(abort_with(
                429,
                "返信の間隔を空けてから、もう一度お試しください。",
            ));
        }
    }
    if let Some(proof) = &proof {
        proof.claim(&mut tx).await?;
    }
    let id = Uuid::new_v4();
    sqlx::query(
        "insert into nabe_twitter.post_replies(id, post_id, parent_reply_id, author_kind, browser_key, display_name, body)
         values ($1, $2, $3, $4, $5, $6, $7)",
    ).bind(id).bind(post).bind(input.parent_reply_id).bind(if viewer.owner { "owner" } else { "guest" })
        .bind(browser).bind(name).bind(body).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(viewer.remember_guest(Response::new(Json(CreatedReply { id })), proof.is_some()))
}

pub(crate) async fn hide_reply(
    Path(id): Path<String>,
    _: Authenticated<Owner>,
) -> Result<NoContent> {
    let id = parse_id(&id)?;
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let mut tx = db.begin().await?;
    let post = sqlx::query_scalar::<_, Uuid>(
        "select post_id from nabe_twitter.post_replies where id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| abort(404))?;
    lock_post(&mut tx, post).await?;
    sqlx::query(
        "with recursive branch(id) as (
             select id from nabe_twitter.post_replies where id = $1
             union all
             select reply.id from nabe_twitter.post_replies reply join branch on reply.parent_reply_id = branch.id
         )
         update nabe_twitter.post_replies set hidden_at = now()
         where id in (select id from branch) and hidden_at is null",
    ).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(NoContent)
}

async fn lock_post(db: &mut PgConnection, id: Uuid) -> Result<()> {
    sqlx::query_scalar::<_, Uuid>(
        "select id from nabe_twitter.posts where id = $1 for no key update",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| abort(404))?;
    Ok(())
}

fn parse_id(id: &str) -> Result<Uuid> {
    id.parse().map_err(|_| abort(404))
}

fn json_body<T: DeserializeOwned>(request: &Request) -> Result<T> {
    serde_json::from_slice(request.content().map(AsRef::as_ref).unwrap_or_default())
        .map_err(|_| abort_with(422, "入力内容を確認してください。"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_limits_count_characters_and_owner_names_cannot_be_overridden() {
        let mut input = NewReply {
            display_name: Some(format!(" {} ", "鍋".repeat(30))),
            body: format!(" {} ", "🫕".repeat(280)),
            parent_reply_id: None,
            token: None,
        };
        let (body, name) = reply_text(&input, false).unwrap();
        assert_eq!(body.chars().count(), 280);
        assert_eq!(name.unwrap().chars().count(), 30);
        input.display_name = Some("鍋".repeat(31));
        assert!(reply_text(&input, false).is_err());
        assert!(reply_text(&input, true).unwrap().1.is_none());
        input.body.push('!');
        assert!(reply_text(&input, true).is_err());
        input.body = " ".into();
        assert!(reply_text(&input, true).is_err());
    }

    #[tokio::test]
    async fn like_writes_are_idempotent_when_database_is_available() {
        let Ok(url) = std::env::var("DISCUSSION_TEST_DATABASE_URL") else {
            return;
        };
        let db = sqlx::PgPool::connect(&url).await.unwrap();
        let mut tx = db.begin().await.unwrap();
        let post = Uuid::new_v4();
        let viewer = Uuid::new_v4();
        sqlx::query(
            "insert into nabe_twitter.posts(id, body, image_keys) values ($1, 'test', '{}')",
        )
        .bind(post)
        .execute(&mut *tx)
        .await
        .unwrap();
        for _ in 0..2 {
            Target::Post
                .set_like(&mut tx, post, viewer, true, true)
                .await
                .unwrap();
        }
        let activity = post_activity(&mut tx, &[post], viewer)
            .await
            .unwrap()
            .remove(&post)
            .unwrap();
        assert_eq!(activity.likes, 1);
        assert!(activity.liked && activity.liked_by_owner);
        for _ in 0..2 {
            Target::Post
                .set_like(&mut tx, post, viewer, true, false)
                .await
                .unwrap();
        }
        let activity = post_activity(&mut tx, &[post], viewer)
            .await
            .unwrap()
            .remove(&post)
            .unwrap();
        assert_eq!(activity.likes, 0);
        assert!(!activity.liked && !activity.liked_by_owner);
        tx.rollback().await.unwrap();
    }
}
