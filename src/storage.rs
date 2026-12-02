use std::{io::Cursor, time::Duration};

use crate::origin::{self, LocalHosts, PathRule, SchemeRule, UrlRules, UsernameRule};
use image::{ImageFormat, ImageReader, Limits};
use laravel::{Result, abort_with, config::Env};
use reqwest::{Client, redirect::Policy};
use url::Url;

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
            .unwrap_or_default();
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(Policy::none())
            .build()
            .map_err(|_| storage_error())?;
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
        if self.service_role.is_empty() {
            return Err(storage_error());
        }
        let response = self
            .http
            .post(self.object_url(&format!("{BUCKET}/{key}")))
            .bearer_auth(&self.service_role)
            .header("apikey", &self.service_role)
            .header("content-type", image.mime)
            .body(image.bytes)
            .send()
            .await
            .map_err(|_| storage_error())?;
        if !response.status().is_success() {
            return Err(storage_error());
        }
        Ok(())
    }

    pub(crate) async fn remove(&self, key: &str) {
        let _ = self
            .http
            .delete(self.object_url(&format!("{BUCKET}/{key}")))
            .bearer_auth(&self.service_role)
            .header("apikey", &self.service_role)
            .send()
            .await;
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
