use crate::{
    passkeys::Owner,
    posts::MAX_UPLOAD_BYTES,
    storage::{Images, Picture},
};
use laravel::{
    Result, abort, abort_with,
    auth::Authenticated,
    axum::Json,
    container::Inject,
    db::{
        self,
        sqlx::{self, Postgres},
    },
    http::{Request, UploadedFile},
};
use serde::Serialize;
use uuid::Uuid;

const BYTES_PER_MIB: f64 = 1024.0 * 1024.0;

fn key(id: Uuid, extension: &str) -> String {
    format!("avatars/{id}.{extension}")
}

fn size_limit_message() -> String {
    format!(
        "アバター画像は {} MiB 以下にしてください。",
        MAX_UPLOAD_BYTES as f64 / BYTES_PER_MIB
    )
}

/// 投稿者のアバター画像の公開 URL。未設定または投稿者が未登録なら `None`。
pub(crate) async fn current_url(images: &Images) -> Result<Option<String>> {
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let key: Option<String> = sqlx::query_scalar("select avatar_key from nabe_twitter.owner")
        .fetch_optional(&mut *db)
        .await?
        .flatten();
    Ok(key.map(|key| images.public_url(&key)))
}

#[laravel::input]
#[validate(anyone)]
struct NewAvatar {
    image: Option<UploadedFile>,
}

#[derive(Serialize)]
pub(crate) struct UpdatedAvatar {
    url: String,
}

pub(crate) async fn update(
    _: Authenticated<Owner>,
    images: Inject<Images>,
    request: Request,
) -> Result<Json<UpdatedAvatar>> {
    let NewAvatar { image } = request.validate().await?;
    let file = image.ok_or_else(|| abort_with(422, "アバター画像を選択してください。"))?;
    if file.size() > MAX_UPLOAD_BYTES {
        return Err(abort_with(422, size_limit_message()));
    }
    let bytes = tokio::fs::read(file.path()).await.map_err(|_| abort(500))?;
    let picture = tokio::task::spawn_blocking(move || Picture::validate(bytes))
        .await
        .map_err(|_| abort(500))??;
    let key = key(Uuid::new_v4(), picture.extension);
    images.upload(&key, picture).await?;
    match replace(&key).await {
        Ok(previous) => {
            if let Some(previous) = previous {
                images.remove(&previous).await;
            }
            Ok(Json(UpdatedAvatar {
                url: images.public_url(&key),
            }))
        }
        Err(error) => {
            images.remove(&key).await;
            Err(error)
        }
    }
}

/// 新しいキーを保存し、置き換え前のキーを返す。
async fn replace(key: &str) -> Result<Option<String>> {
    let mut db = db::default_connection_for::<Postgres>()?.acquire().await?;
    let previous: Option<Option<String>> = sqlx::query_scalar(
        "with previous as (select avatar_key from nabe_twitter.owner)
         update nabe_twitter.owner set avatar_key = $1 returning (select avatar_key from previous)",
    )
    .bind(key)
    .fetch_optional(&mut *db)
    .await?;
    previous.ok_or_else(|| abort(404))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_keys_are_unique_per_upload_and_kept_apart_from_post_images() {
        let id = Uuid::new_v4();
        assert_eq!(key(id, "png"), format!("avatars/{id}.png"));
        assert_ne!(key(Uuid::new_v4(), "png"), key(Uuid::new_v4(), "png"));
    }

    #[test]
    fn size_limit_message_is_built_from_the_upload_limit() {
        assert_eq!(
            size_limit_message(),
            "アバター画像は 3.5 MiB 以下にしてください。"
        );
    }
}
