mod monitoring;
mod passkeys;
mod posts;
mod storage;

use laravel::{
    Application,
    auth::Authenticate,
    config::Env,
    foundation::ApplicationBuilder,
    http::Request,
    inertia::{self, Props},
};
use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
struct OwnerIdentity {
    name: &'static str,
    handle: &'static str,
}

const OWNER_IDENTITY: OwnerIdentity = OwnerIdentity { name: "なべ", handle: "@nabe" };

struct SharedProps {
    sentry_dsn: Option<String>,
}

impl inertia::Middleware for SharedProps {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        Ok(inertia::props! {
            "csrf" => request.session()?.token(),
            "sentryDsn" => self.sentry_dsn.clone(),
            "ownerIdentity" => OWNER_IDENTITY,
        })
    }
}

pub fn application() -> ApplicationBuilder {
    configure(Application::configure())
}

fn configure(builder: ApplicationBuilder) -> ApplicationBuilder {
    let sentry_dsn = monitoring::frontend_dsn(&Env::from_process());
    builder
        .with_env("SESSION_DRIVER", "database")
        .with_env("SESSION_TABLE", "nabe_twitter.sessions")
        .with_env("SESSION_ENCRYPT", "true")
        .with_services(|services| {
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
                web.append(inertia::middleware(SharedProps { sentry_dsn }));
            });
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/", posts::timeline);
                route.get("/login", passkeys::login);
                route.get("/posts/{id}", posts::show);
                route.post("/posts", posts::create).middleware(Authenticate);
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
    application().run()
}
