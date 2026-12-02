use std::{io::Cursor, time::Duration};

use crate::origin::{self, LocalHosts, PathRule, SchemeRule, UrlRules, UsernameRule};
use image::{ImageFormat, ImageReader, Limits};
use laravel::{Result, abort_with, config::Env};
use reqwest::{Client, redirect::Policy};
use url::Url;

use crate::monitoring::{log_cause, logged};

const STORAGE_PATH: &str = "/storage/v1/object";
const BUCKET: &str = "post-images";

pub(crate) struct Images {
    url: Url,
    service_role: String,
    http: Client,
}

impl Images {
    pub(crate) fn from_env(env: &Env) -> Result<Self> {
        let url = env
            .get::<String>("SUPABASE_URL")
            .and_then(|url| Url::parse(&url).ok())
            .filter(|url| {
                origin::conforms(
                    url,
                    &UrlRules {
                        scheme: SchemeRule::HttpsOrLocalHttp(LocalHosts::LocalhostOrLoopbackIp),
                        path: PathRule::Root,
                        username: UsernameRule::Forbidden,
                    },
                )
            })
            .ok_or_else(|| {
                abort_with(
                    500,
                    "SUPABASE_URL に Supabase API のオリジンを設定してください。",
                )
            })?;
        let service_role = env
            .get::<String>("SUPABASE_SERVICE_ROLE_KEY")
            .filter(|key| !key.is_empty())
            .ok_or_else(|| {
                abort_with(
                    500,
                    "SUPABASE_SERVICE_ROLE_KEY に Supabase の service_role キーを設定してください。",
                )
            })?;
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(Policy::none())
            .build()
            .map_err(logged(
                "Supabase Storage 用 HTTP クライアントの構築に失敗",
                storage_error,
            ))?;
        Ok(Self {
            url,
            service_role,
            http,
        })
    }

    pub(crate) fn public_url(&self, key: &str) -> String {
        self.object_url(&format!("public/{BUCKET}/{key}")).into()
    }

    pub(crate) async fn upload(&self, key: &str, image: Picture) -> Result<()> {
        let response = self
            .http
            .post(self.object_url(&format!("{BUCKET}/{key}")))
            .bearer_auth(&self.service_role)
            .header("apikey", &self.service_role)
            .header("content-type", image.mime)
            .body(image.bytes)
            .send()
            .await
            .map_err(logged(
                &format!("投稿画像 {key} の Supabase Storage への送信に失敗"),
                storage_error,
            ))?;
        if !response.status().is_success() {
            log_cause(
                &format!("Supabase Storage が投稿画像 {key} の保存を拒否"),
                response.status(),
            );
            return Err(storage_error());
        }
        Ok(())
    }

    /// ベストエフォートで削除する。失敗は記録するだけで、呼び出し元には返さない。
    pub(crate) async fn remove(&self, key: &str) {
        let context = format!("投稿画像 {key} の削除に失敗");
        match self
            .http
            .delete(self.object_url(&format!("{BUCKET}/{key}")))
            .bearer_auth(&self.service_role)
            .header("apikey", &self.service_role)
            .send()
            .await
        {
            Ok(response) if !response.status().is_success() => {
                log_cause(&context, response.status());
            }
            Ok(_) => {}
            Err(error) => log_cause(&context, error),
        }
    }

    fn object_url(&self, object: &str) -> Url {
        let mut url = self.url.clone();
        url.set_path(&format!("{STORAGE_PATH}/{object}"));
        url
    }
}

fn storage_error() -> laravel::Error {
    abort_with(502, "投稿画像を Supabase Storage に保存できませんでした。")
}

pub(crate) struct Picture {
    bytes: Vec<u8>,
    mime: &'static str,
    pub(crate) extension: &'static str,
}

impl Picture {
    pub(crate) fn validate(bytes: Vec<u8>) -> Result<Self> {
        let invalid = || {
            abort_with(
                422,
                "画像には 4096 × 4096 ピクセル以下の JPEG、PNG、WebP を使用してください。",
            )
        };
        let mut decoder = ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(|_| invalid())?;
        let (mime, extension) = match decoder.format() {
            Some(ImageFormat::Jpeg) => ("image/jpeg", "jpg"),
            Some(ImageFormat::Png) => ("image/png", "png"),
            Some(ImageFormat::WebP) => ("image/webp", "webp"),
            _ => return Err(invalid()),
        };
        let mut limits = Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(128 * 1024 * 1024);
        decoder.limits(limits);
        decoder.decode().map_err(|_| invalid())?;
        Ok(Self {
            bytes,
            mime,
            extension,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_role_key_is_required_at_startup() {
        let url = ("SUPABASE_URL", "http://localhost:54321");
        for env in [
            Env::from_iter([url]),
            Env::from_iter([url, ("SUPABASE_SERVICE_ROLE_KEY", "")]),
        ] {
            let Err(error) = Images::from_env(&env) else {
                panic!("expected a missing key to be rejected")
            };
            assert_eq!(error.status().as_u16(), 500);
        }
        assert!(
            Images::from_env(&Env::from_iter([url, ("SUPABASE_SERVICE_ROLE_KEY", "key")])).is_ok()
        );
    }
}
