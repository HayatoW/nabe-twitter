use std::fmt::Display;

use crate::origin::{self, PathRule, SchemeRule, UrlRules, UsernameRule};
use laravel::{Error, config::Env};
use sentry::{ClientInitGuard, ClientOptions, Level, protocol::Event, types::Dsn};
use url::Url;

pub(crate) fn init(env: &Env) -> Option<ClientInitGuard> {
    let raw = env
        .get::<String>("SENTRY_DSN")
        .filter(|dsn| !dsn.is_empty())?;
    let dsn = match raw.parse::<Dsn>() {
        Ok(dsn) => dsn,
        Err(_) => {
            eprintln!("SENTRY_DSN の形式が正しくないため、Sentry への送信を無効にしました。");
            return None;
        }
    };
    let mut options = ClientOptions::default();
    options.dsn = Some(dsn);
    options.release = sentry::release_name!();
    options.send_default_pii = false;
    Some(sentry::init(options))
}

const TRACES_SAMPLE_RATE: &str = "0.1";

/// `SENTRY_DSN` から、リクエストのトレースを Sentry の OTLP 受け口へ送る `OTEL_*` を導く。
/// 明示的に設定された `OTEL_*` は上書きしない。
pub(crate) fn tracing_env(env: &Env) -> Vec<(&'static str, String)> {
    let mut vars = Vec::new();
    let has_endpoint = [
        "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
        "OTEL_EXPORTER_OTLP_ENDPOINT",
    ]
    .iter()
    .any(|key| is_set(env, key));
    if !has_endpoint {
        let Some(dsn) = env
            .get::<String>("SENTRY_DSN")
            .and_then(|raw| raw.parse::<Dsn>().ok())
        else {
            return vars;
        };
        let port = dsn.port();
        let path = dsn.path().trim_end_matches('/');
        vars.push((
            "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
            format!(
                "{}://{}:{port}{path}/api/{}/integration/otlp/v1/traces",
                dsn.scheme(),
                dsn.host(),
                dsn.project_id(),
            ),
        ));
        vars.push((
            "OTEL_EXPORTER_OTLP_TRACES_HEADERS",
            format!("x-sentry-auth=sentry sentry_key={}", dsn.public_key()),
        ));
    }
    if !is_set(env, "OTEL_TRACES_SAMPLER") {
        // 公開サイトなので、外部から届く `traceparent` には従わず常に一定割合だけ残す。
        vars.push(("OTEL_TRACES_SAMPLER", "traceidratio".to_owned()));
        vars.push(("OTEL_TRACES_SAMPLER_ARG", TRACES_SAMPLE_RATE.to_owned()));
    }
    vars
}

fn is_set(env: &Env, key: &str) -> bool {
    env.get::<String>(key)
        .is_some_and(|value| !value.trim().is_empty())
}

pub(crate) fn frontend_dsn(env: &Env) -> Option<String> {
    let raw = env
        .get::<String>("SENTRY_FRONTEND_DSN")
        .filter(|dsn| !dsn.is_empty())?;
    if !is_public_dsn(&raw) {
        eprintln!(
            "SENTRY_FRONTEND_DSN の形式が正しくないか、公開できない情報を含むため、フロントエンドから Sentry への送信を無効にしました。"
        );
        return None;
    }
    Some(raw)
}

fn is_public_dsn(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    let rules = UrlRules {
        scheme: SchemeRule::Unchecked,
        path: PathRule::Unchecked,
        username: UsernameRule::Allowed,
    };
    raw.parse::<Dsn>().is_ok() && origin::conforms(&url, &rules)
}

pub(crate) fn report(error: &Error) {
    if !sentry::Hub::current()
        .client()
        .is_some_and(|client| client.is_enabled())
    {
        return;
    }
    let status = error.status().as_u16().to_string();
    let location = error
        .location()
        .map_or_else(|| "不明".into(), |location| location.to_string());
    sentry::capture_event(Event {
        level: Level::Error,
        message: Some(format!("Laravel HTTP {status} at {location}")),
        tags: [("http.status_code".to_owned(), status)].into(),
        ..Default::default()
    });
}

/// 失敗の原因を標準エラー出力に残す。Sentry には送らない。
pub(crate) fn log_cause(context: &str, cause: impl Display) {
    eprintln!("{context}: {cause}");
}

/// `map_err` 用。原因を `log_cause` で残してから、利用者向けのエラーを返す。
pub(crate) fn logged<E: Display>(
    context: &str,
    error: impl FnOnce() -> Error,
) -> impl FnOnce(E) -> Error {
    move |cause| {
        log_cause(context, cause);
        error()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentry_is_opt_in_and_only_a_public_dsn_is_shared() {
        let env = Env::default();
        assert!(init(&env).is_none());
        assert!(frontend_dsn(&env).is_none());

        for dsn in [
            "",
            "not-a-dsn",
            "https://public:private@example.invalid/123",
            "https://public@example.invalid/123?token=value",
            "https://public@example.invalid/123#fragment",
        ] {
            assert!(frontend_dsn(&Env::from_iter([("SENTRY_FRONTEND_DSN", dsn)])).is_none());
        }
        let dsn = "https://public@example.invalid/123";
        assert_eq!(
            frontend_dsn(&Env::from_iter([("SENTRY_FRONTEND_DSN", dsn)])).as_deref(),
            Some(dsn)
        );
    }

    #[test]
    fn traces_go_to_the_sentry_project_of_the_dsn_at_ten_percent() {
        assert!(tracing_env(&Env::default()).is_empty());

        let dsn = ("SENTRY_DSN", "https://abc123@o1.ingest.us.sentry.io/42");
        assert_eq!(
            tracing_env(&Env::from_iter([dsn])),
            [
                (
                    "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
                    "https://o1.ingest.us.sentry.io:443/api/42/integration/otlp/v1/traces"
                        .to_owned()
                ),
                (
                    "OTEL_EXPORTER_OTLP_TRACES_HEADERS",
                    "x-sentry-auth=sentry sentry_key=abc123".to_owned()
                ),
                ("OTEL_TRACES_SAMPLER", "traceidratio".to_owned()),
                ("OTEL_TRACES_SAMPLER_ARG", "0.1".to_owned()),
            ]
        );

        let explicit = [
            dsn,
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318"),
            ("OTEL_TRACES_SAMPLER", "always_on"),
        ];
        assert!(tracing_env(&Env::from_iter(explicit)).is_empty());
    }

    #[test]
    fn only_an_error_status_and_source_location_are_reported() {
        let events = sentry::test::with_captured_events(|| {
            report(&laravel::abort_with(502, "詳細情報は送信しない"));
        });
        let [event] = events.as_slice() else {
            panic!("expected one Sentry event")
        };
        assert_eq!(event.tags["http.status_code"], "502");
        assert!(
            event
                .message
                .as_deref()
                .unwrap()
                .starts_with("Laravel HTTP 502 at ")
        );
        assert!(!event.message.as_deref().unwrap().contains("詳細情報"));
        assert!(event.request.is_none());
        assert!(event.user.is_none());
    }

    #[test]
    fn logging_a_cause_keeps_the_user_facing_error() {
        let line = line!() + 1;
        let error = logged("テスト", || laravel::abort_with(502, "利用者向け"))("原因");
        assert_eq!(error.status().as_u16(), 502);
        assert_eq!(error.location().unwrap().line(), line);
    }
}
