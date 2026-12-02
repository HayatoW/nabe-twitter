import {
    startAuthentication,
    startRegistration,
    type PublicKeyCredentialCreationOptionsJSON,
    type PublicKeyCredentialRequestOptionsJSON,
} from '@simplewebauthn/browser';
import { useState, type SubmitEvent } from 'react';
import { router } from '@inertiajs/react';
import { Button } from './Button';
import type { LoginProps, SharedProps } from './page-props';

type PasskeyChallenge<T> = { id: string; options: { publicKey: T } };

async function submit<T = unknown>(path: string, csrf: string, payload: FormData | object, fallback: string): Promise<T | undefined> {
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
        const error: unknown = await response.json().catch(() => null);
        const message = error && typeof error === 'object' && 'message' in error ? error.message : undefined;
        throw new Error(typeof message === 'string' ? message : fallback);
    }
    if (response.status !== 204) return (await response.json()) as T;
}

async function completePasskey<T>(path: string, csrf: string, payload: object, fallback: string, getCredential: (optionsJSON: T) => Promise<object>) {
    const challenge = await submit<PasskeyChallenge<T>>(path + '/options', csrf, payload, fallback);
    if (!challenge) throw new Error(fallback);
    const { id, options } = challenge;
    const credential = await getCredential(options.publicKey);
    await submit(path + '/finish', csrf, { id, credential }, fallback);
}

function useAction() {
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState('');
    async function run(action: () => Promise<void>) {
        setError('');
        setBusy(true);
        try {
            await action();
        } catch (error) {
            setError(error instanceof Error
                ? (error.name === 'NotAllowedError' ? 'パスキーの操作がキャンセルされたか、時間切れになりました。' : error.message)
                : '操作に失敗しました。');
        } finally {
            setBusy(false);
        }
    }
    return { busy, error, run };
}

export function OwnerAccess({ enrolled, csrf }: Pick<LoginProps, 'enrolled' | 'csrf'>) {
    const { busy, error, run } = useAction();

    function onSubmit(event: SubmitEvent<HTMLFormElement>) {
        event.preventDefault();
        const token = new FormData(event.currentTarget).get('token');
        run(async () => {
            if (enrolled) {
                await completePasskey<PublicKeyCredentialRequestOptionsJSON>(
                    '/owner/passkey/sign-in', csrf, {}, 'ログインできませんでした。',
                    (optionsJSON) => startAuthentication({ optionsJSON }),
                );
            } else {
                await completePasskey<PublicKeyCredentialCreationOptionsJSON>(
                    '/owner/passkey/setup', csrf, { token }, 'パスキーを登録できませんでした。',
                    (optionsJSON) => startRegistration({ optionsJSON }),
                );
            }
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

export function Composer({ csrf }: Pick<SharedProps, 'csrf'>) {
    const { busy, error, run } = useAction();

    function onSubmit(event: SubmitEvent<HTMLFormElement>) {
        event.preventDefault();
        const form = event.currentTarget;
        const data = new FormData(form);
        const image = data.get('images[]');
        if (!(image instanceof File) || !image.size) data.delete('images[]');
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
