use crate::{
    discussion::{self, Activity, ReplyQuery, Viewer},
    passkeys::Owner,
    storage::{Images, Picture},
};
use laravel::{
    Result, abort, abort_with,
    auth::{Auth, Authenticated},
    axum::{
        Json,
        extract::{Path, Query},
    },
    container::Inject,
    db::{
        self,
        sqlx::{self, PgConnection, Postgres},
    },
    http::{Request, UploadedFile},
    inertia::{Inertia, Page, props},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

const PAGE_SIZE: i64 = 20;
// 投稿の上限値はここが唯一の定義。DB 側の制約（supabase/migrations）も同じ値にそろえる。
const MAX_BODY_CHARS: usize = 2000;
const MAX_IMAGES: usize = 4;
const BYTES_PER_MIB: u64 = 1024 * 1024;
// 3.5 MiB。Vercel のリクエスト上限に合わせている。
pub(crate) const MAX_UPLOAD_BYTES: u64 = 7 * BYTES_PER_MIB / 2;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PostLimits {
    max_body_chars: usize,
    max_images: usize,
    max_upload_bytes: u64,
}

const POST_LIMITS: PostLimits = PostLimits {
    max_body_chars: MAX_BODY_CHARS,
    max_images: MAX_IMAGES,
    max_upload_bytes: MAX_UPLOAD_BYTES,
};

fn with_thousands_separators(number: usize) -> String {
    let digits = number.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

fn body_limit_message() -> String {
    format!(
        "投稿本文は {} 文字以内で入力してください。",
        with_thousands_separators(MAX_BODY_CHARS)
    )
}

fn image_limit_message() -> String {
    format!(
        "添付画像は{MAX_IMAGES}枚まで、合計 {} MiB 以下にしてください。",
        MAX_UPLOAD_BYTES as f64 / BYTES_PER_MIB as f64
    )
}

#[derive(Deserialize)]
pub(crate) struct TimelineQuery {
    before: Option<Uuid>,
}

#[derive(Serialize)]
pub(crate) struct Post {
    pub(crate) id: Uuid,
    body: String,
    images: Vec<String>,
    created_at: String,
    pub(crate) activity: Activity,
}

type PostRow = (Uuid, String, Vec<String>, String);
type TimelineRow = (Uuid, String, Vec<String>, String, i64, i64, bool, bool);

// `concat!` で各クエリを `&'static str` のまま保てるよう、`const` ではなくリテラルに展開するマクロにしている。
macro_rules! post_columns {
    () => {
        "id, body, image_keys, to_char(created_at at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')"
    };
}

fn post((id, body, keys, created_at): PostRow, images: &Images) -> Post {
    Post {
        id,
        body,
        created_at,
        images: keys.iter().map(|key| images.public_url(key)).collect(),
        activity: Activity::default(),
    }
}

fn social_excerpt(text: &str, limit: usize) -> String {
    let mut chars = text.chars();
    let mut excerpt: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        excerpt.pop();
        excerpt.truncate(excerpt.trim_end().len());
        excerpt.push('…');
    }
    excerpt
}

pub(crate) async fn timeline(
    Query(query): Query<TimelineQuery>,
    auth: Auth<Owner>,
    images: Inject<Images>,
    inertia: Inertia,
    request: Request,
) -> Result<Page> {
    let viewer = Viewer::resolve(&auth, &request).await?;
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    // 投稿といいね・返信の集計を1往復で取得する。DB との往復回数がそのまま応答時間になるため。
    let rows: Vec<TimelineRow> = sqlx::query_as(concat!(
        "select page.*, likes.total, replies.total, coalesce(likes.liked, false), coalesce(likes.owner, false)
         from (select ",
        post_columns!(),
        " from nabe_twitter.posts
            where $1::uuid is null or (created_at, id) < (select created_at, id from nabe_twitter.posts where id = $1)
            order by created_at desc, id desc limit $2
         ) page(id, body, image_keys, created_at)
         cross join lateral (
            select count(*) total, bool_or(browser_key = $3) liked, bool_or(liked_by_owner) owner
            from nabe_twitter.post_likes where post_id = page.id
         ) likes
         cross join lateral (
            select count(*) total from nabe_twitter.post_replies where post_id = page.id and hidden_at is null
         ) replies
         order by page.created_at desc, page.id desc",
    ))
        .bind(query.before).bind(PAGE_SIZE + 1).bind(viewer.key()).fetch_all(&mut *db).await?;
    drop(db);
    let older = (rows.len() > PAGE_SIZE as usize).then(|| rows[PAGE_SIZE as usize - 1].0);
    let posts: Vec<_> = rows
        .into_iter()
        .take(PAGE_SIZE as usize)
        .map(
            |(id, body, keys, created_at, likes, replies, liked, liked_by_owner)| Post {
                activity: Activity::new(likes, replies, liked, liked_by_owner),
                ..post((id, body, keys, created_at), &images)
            },
        )
        .collect();
    Ok(inertia.render(
        "Timeline",
        props! { "posts" => posts, "older" => older, "owner" => viewer.owner, "limits" => POST_LIMITS },
    ))
}

pub(crate) async fn show(
    Path(id): Path<String>,
    Query(query): Query<ReplyQuery>,
    auth: Auth<Owner>,
    images: Inject<Images>,
    inertia: Inertia,
    request: Request,
) -> Result<Page> {
    let id = id.parse::<Uuid>().map_err(|_| abort(404))?;
    let viewer = Viewer::resolve(&auth, &request).await?;
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let (post, replies) = discussion::post_detail(&mut db, id, &images, query, &viewer).await?;
    drop(db);
    let body = post.body.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = if body.is_empty() {
        "投稿 · nabe-twitter".to_owned()
    } else {
        social_excerpt(&body, 70)
    };
    let social = json!({
        "title": title,
        "description": social_excerpt(&body, 160),
        "image": post.images.first(),
        "path": format!("/posts/{}", post.id),
    });
    Ok(inertia
        .render(
            "Post",
            props! { "post" => post, "replies" => replies, "owner" => viewer.owner },
        )
        .with_view_data("post_social", social))
}

// 投稿といいね・返信の集計を1往復で取得する。DB との往復回数がそのまま応答時間になるため。
pub(crate) async fn load(
    db: &mut PgConnection,
    id: Uuid,
    viewer: Uuid,
    images: &Images,
) -> Result<Post> {
    let (id, body, keys, created_at, likes, replies, liked, liked_by_owner): TimelineRow =
        sqlx::query_as(concat!(
        "select post.*, likes.total, replies.total, coalesce(likes.liked, false), coalesce(likes.owner, false)
         from (select ",
        post_columns!(),
        " from nabe_twitter.posts where id = $1) post(id, body, image_keys, created_at)
         cross join lateral (
            select count(*) total, bool_or(browser_key = $2) liked, bool_or(liked_by_owner) owner
            from nabe_twitter.post_likes where post_id = post.id
         ) likes
         cross join lateral (
            select count(*) total from nabe_twitter.post_replies where post_id = post.id and hidden_at is null
         ) replies",
    ))
    .bind(id)
    .bind(viewer)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| abort(404))?;
    Ok(Post {
        activity: Activity::new(likes, replies, liked, liked_by_owner),
        ..post((id, body, keys, created_at), images)
    })
}

#[laravel::input]
#[validate(anyone)]
struct NewPost {
    body: Option<String>,
    #[serde(default)]
    images: Vec<UploadedFile>,
}

#[derive(Serialize)]
pub(crate) struct CreatedPost {
    id: Uuid,
}

pub(crate) async fn create(
    _: Authenticated<Owner>,
    images: Inject<Images>,
    request: Request,
) -> Result<Json<CreatedPost>> {
    let NewPost {
        body,
        images: files,
    } = request.validate().await?;
    let body = body.as_deref().unwrap_or_default().trim();
    if body.is_empty() && files.is_empty() {
        return Err(abort_with(
            422,
            "本文を入力するか、画像を添付してください。",
        ));
    }
    if body.chars().count() > MAX_BODY_CHARS {
        return Err(abort_with(422, body_limit_message()));
    }
    if files.len() > MAX_IMAGES
        || files.iter().map(UploadedFile::size).sum::<u64>() > MAX_UPLOAD_BYTES
    {
        return Err(abort_with(422, image_limit_message()));
    }
    let mut pictures = Vec::new();
    for file in files {
        let bytes = tokio::fs::read(file.path()).await.map_err(|_| abort(500))?;
        pictures.push(
            tokio::task::spawn_blocking(move || Picture::validate(bytes))
                .await
                .map_err(|_| abort(500))??,
        );
    }
    let id = Uuid::new_v4();
    let mut keys: Vec<String> = Vec::new();
    for (index, image) in pictures.into_iter().enumerate() {
        let key = format!("{id}/{index}.{}", image.extension);
        if let Err(error) = images.upload(&key, image).await {
            keys.insert(0, key);
            remove_all(&images, &keys).await;
            return Err(error);
        }
        keys.push(key);
    }
    if let Err(error) = insert_post(id, body, &keys).await {
        remove_all(&images, &keys).await;
        return Err(error);
    }
    Ok(Json(CreatedPost { id }))
}

async fn remove_all(images: &Images, keys: &[String]) {
    for key in keys {
        images.remove(key).await;
    }
}

async fn insert_post(id: Uuid, body: &str, keys: &[String]) -> Result<()> {
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    sqlx::query("insert into nabe_twitter.posts(id, body, image_keys) values ($1, $2, $3)")
        .bind(id)
        .bind(body)
        .bind(keys)
        .execute(&mut *db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_limit_is_three_and_a_half_mebibytes() {
        assert_eq!(MAX_UPLOAD_BYTES, 3_670_016);
    }

    #[test]
    fn limit_messages_are_built_from_the_constants() {
        assert_eq!(
            body_limit_message(),
            "投稿本文は 2,000 文字以内で入力してください。"
        );
        assert_eq!(
            image_limit_message(),
            "添付画像は4枚まで、合計 3.5 MiB 以下にしてください。"
        );
    }

    #[test]
    fn thousands_separators_group_three_digits() {
        assert_eq!(with_thousands_separators(999), "999");
        assert_eq!(with_thousands_separators(1_234_567), "1,234,567");
    }
}
