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

struct ShareCsrf;

impl inertia::Middleware for ShareCsrf {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        Ok(inertia::props! { "csrf" => request.session()?.token() })
    }
}

pub fn application() -> ApplicationBuilder {
    configure(Application::configure())
}

fn configure(builder: ApplicationBuilder) -> ApplicationBuilder {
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
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(ShareCsrf));
            });
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/", posts::timeline);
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
