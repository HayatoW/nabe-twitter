import {
    startAuthentication,
    startRegistration,
    type PublicKeyCredentialCreationOptionsJSON,
    type PublicKeyCredentialRequestOptionsJSON,
} from '@simplewebauthn/browser';
import { useEffect, useRef, useState, type ChangeEvent, type SubmitEvent } from 'react';
import { router } from '@inertiajs/react';
import { Camera, Globe2, ImagePlus, LoaderCircle, X } from 'lucide-react';
import { Button } from './Button';
import OwnerAvatar from './OwnerAvatar';
import type { LoginProps, TimelineProps } from './page-props';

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

const IMAGE_TYPES = ['image/jpeg', 'image/png', 'image/webp'];

export function Composer({ csrf, limits }: Pick<TimelineProps, 'csrf' | 'limits'>) {
    const { maxBodyChars, maxImages, maxUploadBytes } = limits;
    const imageLimit = `最大${maxImages}枚、合計 ${maxUploadBytes / 1024 ** 2} MiB まで`;
    const { busy, error, run } = useAction();
    const [body, setBody] = useState('');
    const [images, setImages] = useState<File[]>([]);
    const [attachmentError, setAttachmentError] = useState('');
    const [expanded, setExpanded] = useState(false);
    const fileInput = useRef<HTMLInputElement>(null);
    const avatarInput = useRef<HTMLInputElement>(null);
    const textarea = useRef<HTMLTextAreaElement>(null);
    const length = Array.from(body.trim()).length;
    const canPost = (length > 0 || images.length > 0) && length <= maxBodyChars && !busy;

    useEffect(() => {
        const input = textarea.current;
        if (!input) return;
        input.style.height = 'auto';
        input.style.height = `${input.scrollHeight}px`;
    }, [body]);

    function addImages(event: ChangeEvent<HTMLInputElement>) {
        const selected = Array.from(event.currentTarget.files ?? []);
        event.currentTarget.value = '';
        if (!selected.length) return;
        const next = [...images, ...selected];
        if (next.length > maxImages || next.reduce((total, image) => total + image.size, 0) > maxUploadBytes) {
            setAttachmentError(`添付画像は${maxImages}枚まで、合計 ${maxUploadBytes / 1024 ** 2} MiB 以下にしてください。`);
            return;
        }
        if (selected.some((image) => !IMAGE_TYPES.includes(image.type))) {
            setAttachmentError('JPEG、PNG、WebP の画像を選択してください。');
            return;
        }
        setAttachmentError('');
        setImages(next);
        setExpanded(true);
    }

    function onSubmit(event: SubmitEvent<HTMLFormElement>) {
        event.preventDefault();
        if (!canPost) return;
        const data = new FormData();
        data.set('body', body);
        images.forEach((image) => data.append('images[]', image));
        run(async () => {
            await submit('/posts', csrf, data, '投稿できませんでした。');
            setBody('');
            setImages([]);
            setAttachmentError('');
            setExpanded(false);
            if (window.location.search) router.visit('/');
            else router.reload();
        });
    }

    function changeAvatar(event: ChangeEvent<HTMLInputElement>) {
        const image = event.currentTarget.files?.[0];
        event.currentTarget.value = '';
        if (!image) return;
        if (!IMAGE_TYPES.includes(image.type)) {
            setAttachmentError('JPEG、PNG、WebP の画像を選択してください。');
            return;
        }
        if (image.size > maxUploadBytes) {
            setAttachmentError(`アバター画像は ${maxUploadBytes / 1024 ** 2} MiB 以下にしてください。`);
            return;
        }
        setAttachmentError('');
        const data = new FormData();
        data.set('image', image);
        run(async () => {
            await submit('/owner/avatar', csrf, data, 'アバター画像を変更できませんでした。');
            router.reload();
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
            <div>
                <input ref={avatarInput} hidden type="file" aria-label="アバター画像を選択" accept={IMAGE_TYPES.join(',')} disabled={busy} onChange={changeAvatar} />
                <button className="composer-avatar-button" type="button" aria-label="アバター画像を変更" title="アバター画像を変更"
                    disabled={busy} onClick={() => avatarInput.current?.click()}>
                    <OwnerAvatar className="composer-avatar" />
                    <Camera aria-hidden="true" />
                </button>
            </div>
            <form className="composer-form" onSubmit={onSubmit} aria-busy={busy}>
                <div className="composer-account">
                    <span><strong>なべ</strong> <span>@nabe</span></span>
                    <Button className="composer-signout" type="button" variant="outline" size="sm" onClick={signOut} disabled={busy}>ログアウト</Button>
                </div>
                <textarea ref={textarea} name="body" rows={2} aria-label="投稿本文" placeholder="いまどうしてる？"
                    value={body} disabled={busy} onFocus={() => setExpanded(true)} onChange={(event) => setBody(event.currentTarget.value)}
                    aria-invalid={length > maxBodyChars} aria-describedby={length > maxBodyChars ? 'composer-length' : undefined} />
                {images.length > 0 && <div className="composer-previews" data-count={images.length} aria-label="添付画像のプレビュー">
                    {images.map((image, index) => <ComposerImage key={index} file={image} index={index} disabled={busy} onRemove={() => {
                        setImages(images.filter((_, current) => current !== index));
                        setAttachmentError('');
                    }} />)}
                </div>}
                {expanded && <p className="composer-visibility"><Globe2 aria-hidden="true" />すべてのユーザーに公開</p>}
                {(attachmentError || error) && <p className="composer-error" role="alert">{attachmentError || error}</p>}
                <div className="composer-toolbar">
                    <input ref={fileInput} hidden type="file" aria-label="画像を添付" aria-describedby="composer-image-help"
                        accept={IMAGE_TYPES.join(',')} multiple disabled={busy || images.length === maxImages} onChange={addImages} />
                    <Button className="composer-image-button" type="button" variant="outline" aria-label="画像を追加" aria-describedby="composer-image-help"
                        title={`画像を追加（最大${maxImages}枚）`} disabled={busy || images.length === maxImages} onClick={() => fileInput.current?.click()}>
                        <ImagePlus aria-hidden="true" />
                    </Button>
                    <span id="composer-image-help" className="sr-only">JPEG、PNG、WebP、{imageLimit}</span>
                    <div className="composer-submit">
                        {length > 0 && <span id="composer-length" className="composer-length" data-over={length > maxBodyChars} role="status" aria-label={`残り${maxBodyChars - length}文字`}>
                            <svg className="composer-progress" viewBox="0 0 24 24" aria-hidden="true">
                                <circle className="composer-progress-track" cx="12" cy="12" r="10" />
                                <circle cx="12" cy="12" r="10" pathLength="100" strokeDasharray={`${Math.min(length / maxBodyChars, 1) * 100} 100`} />
                            </svg>
                            {length >= maxBodyChars - 100 && <span>{maxBodyChars - length}</span>}
                        </span>}
                        <Button className="composer-post" disabled={!canPost}>
                            {busy && <LoaderCircle className="composer-spinner" aria-hidden="true" />}{busy ? '送信中…' : 'ポストする'}
                        </Button>
                    </div>
                </div>
            </form>
        </section>
    );
}

function ComposerImage({ file, index, disabled, onRemove }: { file: File; index: number; disabled: boolean; onRemove: () => void }) {
    const [url, setUrl] = useState('');
    useEffect(() => {
        const preview = URL.createObjectURL(file);
        setUrl(preview);
        return () => URL.revokeObjectURL(preview);
    }, [file]);

    return <div className="composer-preview">
        {url && <img src={url} alt={`添付予定の画像 ${index + 1}`} />}
        <Button className="composer-remove" type="button" aria-label={`画像 ${index + 1} を削除`} disabled={disabled} onClick={onRemove}>
            <X aria-hidden="true" />
        </Button>
    </div>;
}
