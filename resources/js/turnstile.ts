type Action = 'like' | 'reply';

type Turnstile = {
    render(container: HTMLElement, options: {
        sitekey: string;
        action: Action;
        execution: 'execute';
        appearance: 'interaction-only';
        'response-field': false;
        callback: (token: string) => void;
        'error-callback': () => void;
        'expired-callback': () => void;
        'timeout-callback': () => void;
    }): string;
    execute(widget: string): void;
    remove(widget: string): void;
};

declare global {
    interface Window { turnstile?: Turnstile }
}

let loading: Promise<Turnstile> | undefined;

function loadTurnstile() {
    if (window.turnstile) return Promise.resolve(window.turnstile);
    if (!loading) {
        loading = new Promise<Turnstile>((resolve, reject) => {
            const script = document.createElement('script');
            function fail() {
                clearTimeout(timer);
                script.remove();
                reject(new Error('ボット確認を読み込めませんでした。'));
            }
            const timer = window.setTimeout(fail, 10000);
            script.src = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit';
            script.async = true;
            script.onload = () => {
                const api = window.turnstile;
                if (!api) return fail();
                clearTimeout(timer);
                resolve(api);
            };
            script.onerror = fail;
            document.head.append(script);
        }).catch((error: unknown) => {
            loading = undefined;
            throw error;
        });
    }
    return loading;
}

export async function verifyVisitor(container: HTMLElement | null, siteKey: string | null, action: Action, signal: AbortSignal) {
    if (!container || !siteKey) throw new Error('現在ボット確認を利用できません。');
    const api = await loadTurnstile();
    signal.throwIfAborted();
    let widget: string | undefined;
    let abort: (() => void) | undefined;
    try {
        return await new Promise<string>((resolve, reject) => {
            abort = () => reject(signal.reason);
            signal.addEventListener('abort', abort, { once: true });
            const fail = () => reject(new Error('ボット確認が完了していません。もう一度お試しください。'));
            widget = api.render(container, {
                sitekey: siteKey,
                action,
                execution: 'execute',
                appearance: 'interaction-only',
                'response-field': false,
                callback: resolve,
                'error-callback': fail,
                'expired-callback': fail,
                'timeout-callback': fail,
            });
            api.execute(widget);
        });
    } finally {
        if (abort) signal.removeEventListener('abort', abort);
        if (widget) api.remove(widget);
    }
}
