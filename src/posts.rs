use crate::{
    passkeys::{self, Owner},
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
        sqlx::{self, Postgres},
    },
    http::{Request, UploadedFile},
    inertia::{Inertia, Page, props},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const PAGE_SIZE: i64 = 20;
const MAX_IMAGES: usize = 4;
const MAX_UPLOAD_BYTES: u64 = 3_670_016;

#[derive(Deserialize)]
pub(crate) struct TimelineQuery {
    before: Option<Uuid>,
}

#[derive(Serialize)]
struct Post {
    id: Uuid,
    body: String,
    images: Vec<String>,
    created_at: String,
}

type PostRow = (Uuid, String, Vec<String>, String);

fn post((id, body, keys, created_at): PostRow, images: &Images) -> Post {
    Post {
        id,
        body,
        created_at,
        images: keys.iter().map(|key| images.public_url(key)).collect(),
    }
}

pub(crate) async fn timeline(
    Query(query): Query<TimelineQuery>,
    auth: Auth<Owner>,
    images: Inject<Images>,
    inertia: Inertia,
) -> Result<Page> {
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let rows: Vec<PostRow> = sqlx::query_as(
        "select id, body, image_keys, to_char(created_at at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
         from nabe_twitter.posts
         where $1::uuid is null or (created_at, id) < (select created_at, id from nabe_twitter.posts where id = $1)
         order by created_at desc, id desc limit $2",
    )
        .bind(query.before).bind(PAGE_SIZE + 1).fetch_all(&mut *db).await?;
    drop(db);
    let older = (rows.len() > PAGE_SIZE as usize).then(|| rows[PAGE_SIZE as usize - 1].0);
    let posts: Vec<_> = rows
        .into_iter()
        .take(PAGE_SIZE as usize)
        .map(|row| post(row, &images))
        .collect();
    let owner = auth.user().await?.is_some();
    let enrolled = owner || passkeys::enrolled().await?;
    Ok(inertia.render(
        "Timeline",
        props! { "posts" => posts, "older" => older, "owner" => owner, "enrolled" => enrolled },
    ))
}

pub(crate) async fn show(
    Path(id): Path<String>,
    images: Inject<Images>,
    inertia: Inertia,
) -> Result<Page> {
    let id = id.parse::<Uuid>().map_err(|_| abort(404))?;
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let row: PostRow = sqlx::query_as(
        "select id, body, image_keys, to_char(created_at at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
         from nabe_twitter.posts where id = $1",
    )
        .bind(id).fetch_optional(&mut *db).await?.ok_or_else(|| abort(404))?;
    Ok(inertia.render("Post", props! { "post" => post(row, &images) }))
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
    if body.chars().count() > 2000 {
        return Err(abort_with(
            422,
            "投稿本文は 2,000 文字以内で入力してください。",
        ));
    }
    if files.len() > MAX_IMAGES
        || files.iter().map(UploadedFile::size).sum::<u64>() > MAX_UPLOAD_BYTES
    {
        return Err(abort_with(
            422,
            "添付画像は4枚まで、合計 3.5 MiB 以下にしてください。",
        ));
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
            images.remove(&key).await;
            for key in &keys {
                images.remove(key).await;
            }
            return Err(error);
        }
        keys.push(key);
    }
    if let Err(error) = insert_post(id, body, &keys).await {
        for key in &keys {
            images.remove(key).await;
        }
        return Err(error);
    }
    Ok(Json(CreatedPost { id }))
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
