use std::fmt::Display;

use crate::origin::{self, PathRule, SchemeRule, UrlRules, UsernameRule};
use laravel::{Error, config::Env};
use opentelemetry::{
    Context, KeyValue,
    trace::{Link, SpanKind, TraceContextExt, TraceId},
};
use opentelemetry_otlp::{SpanExporter, WithExportConfig, WithHttpConfig};
use opentelemetry_sdk::{
    Resource,
    trace::{SamplingDecision, SamplingResult, SdkTracerProvider, ShouldSample},
};
use sentry::{ClientInitGuard, ClientOptions, Level, protocol::Event, types::Dsn};
use url::Url;
use uuid::Uuid;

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

const TRACES_SAMPLE_RATE: f64 = 0.1;

/// `SENTRY_DSN` のプロジェクトへ、リクエストのトレースを OTLP で送るプロバイダー。
/// `OTEL_*` で送信先を明示した場合や止めた場合は、フレームワークの設定に任せる。
pub(crate) fn tracer_provider(env: &Env) -> Option<SdkTracerProvider> {
    let (endpoint, auth) = sentry_otlp(env)?;
    let exporter = SpanExporter::builder()
        .with_http()
        .with_endpoint(endpoint)
        .with_headers([("x-sentry-auth".to_owned(), auth)].into())
        .build()
        .map_err(|error| log_cause("Sentry へのトレース送信を無効にしました", error))
        .ok()?;
    let service = env
        .get::<String>("APP_NAME")
        .unwrap_or_else(|| env!("CARGO_PKG_NAME").to_owned());
    Some(
        SdkTracerProvider::builder()
            .with_batch_exporter(exporter)
            .with_resource(Resource::builder().with_service_name(service).build())
            .with_sampler(RequestRatio(TRACES_SAMPLE_RATE))
            .build(),
    )
}

fn sentry_otlp(env: &Env) -> Option<(String, String)> {
    let overridden = [
        "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
        "OTEL_EXPORTER_OTLP_ENDPOINT",
    ]
    .iter()
    .any(|key| is_set(env, key));
    let disabled = env.get("OTEL_SDK_DISABLED").unwrap_or(false)
        || env
            .get::<String>("OTEL_TRACES_EXPORTER")
            .is_some_and(|exporter| exporter.trim().eq_ignore_ascii_case("none"));
    if overridden || disabled {
        return None;
    }
    let dsn = env.get::<String>("SENTRY_DSN")?.parse::<Dsn>().ok()?;
    let endpoint = format!(
        "{}://{}:{}{}/api/{}/integration/otlp/v1/traces",
        dsn.scheme(),
        dsn.host(),
        dsn.port(),
        dsn.path().trim_end_matches('/'),
        dsn.project_id(),
    );
    Some((endpoint, format!("sentry sentry_key={}", dsn.public_key())))
}

/// リクエストごとに乱数で残すかを決め、その中のスパンはリクエストに従う。
/// 公開サイトなので、外部から届く `traceparent` のトレース ID にも sampled フラグにも従わない。
#[derive(Clone, Debug)]
struct RequestRatio(f64);

impl ShouldSample for RequestRatio {
    fn should_sample(
        &self,
        parent: Option<&Context>,
        _trace_id: TraceId,
        _name: &str,
        _kind: &SpanKind,
        _attributes: &[KeyValue],
        _links: &[Link],
    ) -> SamplingResult {
        let parent = parent
            .filter(|context| context.has_active_span())
            .map(|context| context.span().span_context().clone());
        let sampled = match &parent {
            Some(local) if !local.is_remote() => local.is_sampled(),
            _ => {
                let roll = (Uuid::new_v4().as_u128() >> 75) as f64 / (1u64 << 53) as f64;
                roll < self.0
            }
        };
        SamplingResult {
            decision: if sampled {
                SamplingDecision::RecordAndSample
            } else {
                SamplingDecision::Drop
            },
            attributes: Vec::new(),
            trace_state: parent
                .map(|parent| parent.trace_state().clone())
                .unwrap_or_default(),
        }
    }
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
    fn traces_go_to_the_sentry_project_of_the_dsn() {
        assert!(sentry_otlp(&Env::default()).is_none());

        let dsn = ("SENTRY_DSN", "https://abc123@o1.ingest.us.sentry.io/42");
        assert_eq!(
            sentry_otlp(&Env::from_iter([dsn])),
            Some((
                "https://o1.ingest.us.sentry.io:443/api/42/integration/otlp/v1/traces".to_owned(),
                "sentry sentry_key=abc123".to_owned()
            ))
        );
        for explicit in [
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318"),
            ("OTEL_SDK_DISABLED", "true"),
            ("OTEL_TRACES_EXPORTER", "none"),
        ] {
            assert!(sentry_otlp(&Env::from_iter([dsn, explicit])).is_none());
        }
    }

    #[test]
    fn a_caller_cannot_choose_which_requests_are_traced() {
        use opentelemetry::trace::{SpanContext, SpanId, TraceFlags, TraceState};

        let parent = |flags, remote| {
            Context::new().with_remote_span_context(SpanContext::new(
                TraceId::from(1_u128),
                SpanId::from(1_u64),
                flags,
                remote,
                TraceState::default(),
            ))
        };
        let sampled = |sampler: &RequestRatio, parent: Option<&Context>| {
            let result = sampler.should_sample(
                parent,
                TraceId::from(1_u128),
                "GET /",
                &SpanKind::Server,
                &[],
                &[],
            );
            result.decision == SamplingDecision::RecordAndSample
        };

        let forced = parent(TraceFlags::SAMPLED, true);
        assert!(!sampled(&RequestRatio(0.0), Some(&forced)));
        assert!(sampled(&RequestRatio(1.0), None));
        let kept = (0..2000)
            .filter(|_| sampled(&RequestRatio(0.1), Some(&forced)))
            .count();
        assert!((100..300).contains(&kept), "kept {kept} of 2000");

        // リクエスト内のスパンは、リクエストの判定に従う。
        assert!(sampled(
            &RequestRatio(0.0),
            Some(&parent(TraceFlags::SAMPLED, false))
        ));
        assert!(!sampled(
            &RequestRatio(1.0),
            Some(&parent(TraceFlags::NOT_SAMPLED, false))
        ));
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
