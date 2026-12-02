import type { ReactElement } from 'react';
import type { SharedProps } from './page-props';

export async function withMonitoring(dsn: SharedProps['sentryDsn'], app: ReactElement) {
    if (!dsn) return app;

    try {
        const Sentry = await import('@sentry/react');
        Sentry.init({
            dsn,
            dataCollection: { userInfo: false },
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
    } catch (error) {
        console.warn('Sentry を読み込めなかったため、フロントエンドのエラー送信を無効にしました。', error);
        return app;
    }
}
