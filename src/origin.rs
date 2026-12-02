use url::Url;

/// 環境変数で受け取る URL の検証ルール。パスワード・クエリ・フラグメントは常に拒否する。
pub(crate) struct UrlRules {
    pub(crate) scheme: SchemeRule,
    pub(crate) path: PathRule,
    pub(crate) username: UsernameRule,
}

pub(crate) enum SchemeRule {
    /// https、または指定したローカルホストに限り http。
    HttpsOrLocalHttp(LocalHosts),
    /// スキームは呼び出し側（Sentry の DSN パーサー）が検証する。
    Unchecked,
}

pub(crate) enum LocalHosts {
    /// WebAuthn の RP ID はドメイン必須なので、ループバック IP は認めない。
    Localhost,
    LocalhostOrLoopbackIp,
}

pub(crate) enum PathRule {
    Root,
    /// Sentry の DSN はパスにプロジェクト ID を持つ。
    Unchecked,
}

pub(crate) enum UsernameRule {
    Forbidden,
    /// Sentry の DSN はユーザー名が公開鍵。
    Allowed,
}

pub(crate) fn conforms(url: &Url, rules: &UrlRules) -> bool {
    let scheme_ok = match &rules.scheme {
        SchemeRule::HttpsOrLocalHttp(hosts) => {
            url.scheme() == "https" || (url.scheme() == "http" && hosts.contains(url.host_str()))
        }
        SchemeRule::Unchecked => true,
    };
    let path_ok = match rules.path {
        PathRule::Root => url.path() == "/",
        PathRule::Unchecked => true,
    };
    let username_ok = match rules.username {
        UsernameRule::Forbidden => url.username().is_empty(),
        UsernameRule::Allowed => true,
    };
    scheme_ok
        && path_ok
        && username_ok
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
}

impl LocalHosts {
    fn contains(&self, host: Option<&str>) -> bool {
        match self {
            Self::Localhost => host == Some("localhost"),
            Self::LocalhostOrLoopbackIp => matches!(host, Some("localhost" | "127.0.0.1")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEBAUTHN: UrlRules = UrlRules {
        scheme: SchemeRule::HttpsOrLocalHttp(LocalHosts::Localhost),
        path: PathRule::Root,
        username: UsernameRule::Forbidden,
    };
    const SUPABASE: UrlRules = UrlRules {
        scheme: SchemeRule::HttpsOrLocalHttp(LocalHosts::LocalhostOrLoopbackIp),
        path: PathRule::Root,
        username: UsernameRule::Forbidden,
    };
    const DSN: UrlRules = UrlRules {
        scheme: SchemeRule::Unchecked,
        path: PathRule::Unchecked,
        username: UsernameRule::Allowed,
    };

    fn conforms_to(rules: &UrlRules, url: &str) -> bool {
        conforms(&Url::parse(url).unwrap(), rules)
    }

    #[test]
    fn accepts_https_and_local_http_origins() {
        for rules in [&WEBAUTHN, &SUPABASE] {
            assert!(conforms_to(rules, "https://example.com"));
            assert!(conforms_to(rules, "https://example.com:8443/"));
            assert!(conforms_to(rules, "http://localhost:8000"));
            assert!(conforms_to(rules, "HTTP://LOCALHOST:8000"));
        }
    }

    #[test]
    fn rejects_anything_beyond_a_bare_origin() {
        for rules in [&WEBAUTHN, &SUPABASE] {
            assert!(!conforms_to(rules, "http://example.com"));
            assert!(!conforms_to(rules, "http://localhost.example.com"));
            assert!(!conforms_to(rules, "http://[::1]:8000"));
            assert!(!conforms_to(rules, "ftp://localhost"));
            assert!(!conforms_to(rules, "https://example.com/app"));
            assert!(!conforms_to(rules, "https://user@example.com"));
            assert!(!conforms_to(rules, "https://:secret@example.com"));
            assert!(!conforms_to(rules, "https://example.com/?"));
            assert!(!conforms_to(rules, "https://example.com/?a=b"));
            assert!(!conforms_to(rules, "https://example.com/#"));
            assert!(!conforms_to(rules, "https://example.com/#top"));
        }
    }

    #[test]
    fn loopback_ip_over_http_depends_on_local_hosts() {
        assert!(!conforms_to(&WEBAUTHN, "http://127.0.0.1:54321"));
        assert!(conforms_to(&SUPABASE, "http://127.0.0.1:54321"));
    }

    #[test]
    fn dsn_rules_only_reject_password_query_and_fragment() {
        assert!(conforms_to(&DSN, "https://public@o1.ingest.sentry.io/42"));
        assert!(conforms_to(&DSN, "http://public@sentry.example.com/42"));
        assert!(!conforms_to(
            &DSN,
            "https://public:secret@o1.ingest.sentry.io/42"
        ));
        assert!(!conforms_to(
            &DSN,
            "https://public@o1.ingest.sentry.io/42?a=b"
        ));
        assert!(!conforms_to(
            &DSN,
            "https://public@o1.ingest.sentry.io/42#top"
        ));
    }
}
