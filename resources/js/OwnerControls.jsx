import { startAuthentication, startRegistration } from '@simplewebauthn/browser';
import { useState } from 'react';
import { router } from '@inertiajs/react';
import { Button } from './Button';

async function submit(path, csrf, payload, fallback) {
    const multipart = payload instanceof FormData;
    const response = await fetch(path, {
        method: 'POST',
        headers: {
            Accept: 'application/json',
            'X-CSRF-TOKEN': csrf,
            ...(!multipart && { 'Content-Type': 'application/json' }),
        },
        body: multipart ? payload : JSON.stringify(payload),
    });
    if (!response.ok) {
        const error = await response.json().catch(() => null);
        throw new Error(error?.message ?? fallback);
    }
    if (response.status !== 204) return response.json();
}

function useAction() {
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState('');
    async function run(action) {
        setError('');
        setBusy(true);
        try {
            await action();
        } catch (error) {
            setError(error.name === 'NotAllowedError' ? 'パスキーの操作がキャンセルされたか、時間切れになりました。' : error.message);
        } finally {
            setBusy(false);
        }
    }
    return { busy, error, run };
}

export function OwnerAccess({ enrolled, csrf }) {
    const { busy, error, run } = useAction();

    function onSubmit(event) {
        event.preventDefault();
        const token = new FormData(event.currentTarget).get('token');
        run(async () => {
            const action = enrolled ? 'sign-in' : 'setup';
            const path = '/owner/passkey/' + action;
            const fallback = enrolled ? 'ログインできませんでした。' : 'パスキーを登録できませんでした。';
            const { id, options } = await submit(path + '/options', csrf, enrolled ? {} : { token }, fallback);
            const credential = enrolled
                ? await startAuthentication({ optionsJSON: options.publicKey })
                : await startRegistration({ optionsJSON: options.publicKey });
            await submit(path + '/finish', csrf, { id, credential }, fallback);
            window.location.assign('/');
        });
    }

    return (
        <form className="owner-form" onSubmit={onSubmit}>
            {!enrolled && (
                <label>
                    セットアップトークン
                    <input name="token" type="password" autoComplete="off" required />
                </label>
            )}
            <Button disabled={busy}>{enrolled ? 'パスキーでログイン' : 'パスキーを登録'}</Button>
            {error && <p role="alert">{error}</p>}
        </form>
    );
}

export function Composer({ csrf }) {
    const { busy, error, run } = useAction();

    function onSubmit(event) {
        event.preventDefault();
        const form = event.currentTarget;
        const data = new FormData(form);
        if (!data.get('images[]')?.size) data.delete('images[]');
        run(async () => {
            await submit('/posts', csrf, data, '投稿できませんでした。');
            form.reset();
            if (window.location.search) router.visit('/');
            else router.reload();
        });
    }

    function signOut() {
        run(async () => {
            await submit('/owner/sign-out', csrf, {}, 'ログアウトできませんでした。');
            window.location.assign('/');
        });
    }

    return (
        <section className="composer" aria-label="新規投稿">
            <Button type="button" variant="outline" size="sm" onClick={signOut} disabled={busy}>ログアウト</Button>
            <form className="owner-form" onSubmit={onSubmit}>
                <label>
                    投稿本文
                    <textarea name="body" rows={3} placeholder="いまどうしてる？" />
                </label>
                <label>
                    画像（最大4枚、合計 3.5 MiB まで）
                    <input name="images[]" type="file" accept="image/jpeg,image/png,image/webp" multiple />
                </label>
                <Button disabled={busy}>投稿する</Button>
            </form>
            {error && <p role="alert">{error}</p>}
        </section>
    );
}
