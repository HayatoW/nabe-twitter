mod avatar;
mod discussion;
mod monitoring;
mod origin;
mod passkeys;
mod posts;
mod storage;
mod turnstile;

use laravel::{
    Application,
    auth::Authenticate,
    config::Env,
    db::{self, sqlx::Postgres},
    foundation::ApplicationBuilder,
    http::Request,
    inertia::{self, Props},
};
use serde::Serialize;

#[derive(Serialize)]
struct OwnerIdentity {
    name: &'static str,
    handle: &'static str,
    avatar: Option<String>,
}

const OWNER_NAME: &str = "なべ";
const OWNER_HANDLE: &str = "@nabe";

struct SharedProps {
    sentry_dsn: Option<String>,
    turnstile_site_key: Option<String>,
}

impl inertia::Middleware for SharedProps {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let session = request.session()?;
        let images = laravel::container::resolve::<storage::Images>().await?;
        let owner_identity = OwnerIdentity {
            name: OWNER_NAME,
            handle: OWNER_HANDLE,
            avatar: avatar::current_url(&images).await?,
        };
        Ok(inertia::props! {
            "csrf" => session.token(),
            "sentryDsn" => self.sentry_dsn.clone(),
            "turnstileSiteKey" => self.turnstile_site_key.clone(),
            "guestVerified" => discussion::guest_verified(request),
            "ownerIdentity" => owner_identity,
        })
    }
}

pub fn application() -> ApplicationBuilder {
    configure(Application::configure())
}

fn configure(builder: ApplicationBuilder) -> ApplicationBuilder {
    let env = Env::from_process();
    let sentry_dsn = monitoring::frontend_dsn(&env);
    let tracer_provider = monitoring::tracer_provider(&env);
    let turnstile = turnstile::Turnstile::from_env(&env);
    let turnstile_site_key = turnstile.site_key().map(str::to_owned);
    builder
        .with_logging(move |logging, _| {
            if let Some(provider) = tracer_provider {
                logging.tracer_provider(provider);
            }
        })
        .with_env("SESSION_DRIVER", "database")
        .with_env("SESSION_TABLE", "nabe_twitter.sessions")
        .with_env("SESSION_ENCRYPT", "true")
        .with_services(move |services| {
            services.instance(turnstile);
            services.instance(passkeys::Owners);
            services.singleton(|_| async { passkeys::Passkeys::from_env(&Env::from_process()) });
            services.singleton(|_| async { storage::Images::from_env(&Env::from_process()) });
        })
        .with_auth(|auth, _| {
            auth.session::<passkeys::Owners>();
        })
        .with_errors(|errors, _| {
            errors.report_all(monitoring::report);
        })
        .with_middleware(move |middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(SharedProps {
                    sentry_dsn,
                    turnstile_site_key,
                }));
            });
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/", posts::timeline);
                route.get("/login", passkeys::login);
                route.get("/posts/{id}", posts::show);
                route.post("/posts", posts::create).middleware(Authenticate);
                route.put("/posts/{id}/like", discussion::post_like);
                route.delete("/posts/{id}/like", discussion::post_like);
                route.post("/posts/{id}/replies", discussion::create_reply);
                route.get("/replies/{id}", discussion::reply_detail);
                route.put("/replies/{id}/like", discussion::reply_like);
                route.delete("/replies/{id}/like", discussion::reply_like);
                route
                    .delete("/replies/{id}", discussion::hide_reply)
                    .middleware(Authenticate);
                route
                    .post("/owner/avatar", avatar::update)
                    .middleware(Authenticate);
                route.post("/owner/passkey/setup/options", passkeys::start_setup);
                route.post("/owner/passkey/setup/finish", passkeys::finish_setup);
                route.post("/owner/passkey/sign-in/options", passkeys::start_sign_in);
                route.post("/owner/passkey/sign-in/finish", passkeys::finish_sign_in);
                route
                    .post("/owner/sign-out", passkeys::sign_out)
                    .middleware(Authenticate);
            });
        })
}

pub fn run() -> std::process::ExitCode {
    let _sentry = monitoring::init(&Env::from_process());
    application()
        .booted(|_| async {
            laravel::task::spawn(warm_database());
        })
        .run()
}

/// 起動直後の最初のページは DB 接続を 2 本、順番に張るのを待っていた。起動時に並行して張っておく。
async fn warm_database() {
    let warmed = async {
        let pool = db::default_connection_for::<Postgres>()?;
        tokio::try_join!(pool.acquire(), pool.acquire()).map(drop)
    };
    if let Err(cause) = warmed.await {
        monitoring::log_cause("起動時の DB 接続の確立に失敗", cause);
    }
}
