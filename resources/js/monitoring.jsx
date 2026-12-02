export async function withMonitoring(dsn, app) {
    if (!dsn) return app;

    try {
        const Sentry = await import('@sentry/react');
        Sentry.init({
            dsn,
            sendDefaultPii: false,
            defaultIntegrations: false,
            integrations: [
                Sentry.globalHandlersIntegration(),
                Sentry.browserApiErrorsIntegration(),
                Sentry.dedupeIntegration(),
            ],
            beforeSend(event) {
                delete event.request;
                delete event.user;
                delete event.breadcrumbs;
                return event;
            },
        });
        return (
            <Sentry.ErrorBoundary fallback={<p role="alert">ページを表示できませんでした。再読み込みしてください。</p>}>
                {app}
            </Sentry.ErrorBoundary>
        );
    } catch {
        return app;
    }
}
