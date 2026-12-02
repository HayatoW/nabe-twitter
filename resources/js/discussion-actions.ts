import { useEffect, useRef, useState } from 'react';

export function useDiscussionAction() {
    const pending = useRef<AbortController | null>(null);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState('');

    useEffect(() => () => pending.current?.abort(), []);

    async function run(action: (signal: AbortSignal) => Promise<void>) {
        if (pending.current) return;
        const controller = new AbortController();
        pending.current = controller;
        setError('');
        setBusy(true);
        try {
            await action(controller.signal);
        } catch (reason) {
            if (!controller.signal.aborted) {
                setError(reason instanceof Error ? reason.message : '操作を完了できませんでした。');
            }
        } finally {
            pending.current = null;
            if (!controller.signal.aborted) setBusy(false);
        }
    }

    return { busy, error, run };
}

export async function writeDiscussion(
    url: string, method: 'PUT' | 'DELETE' | 'POST', csrf: string,
    payload: object | undefined, signal: AbortSignal,
) {
    const response = await fetch(url, {
        method,
        headers: { Accept: 'application/json', 'X-CSRF-TOKEN': csrf, ...(payload && { 'Content-Type': 'application/json' }) },
        body: payload ? JSON.stringify(payload) : undefined,
        signal,
    });
    if (!response.ok) {
        const error: unknown = await response.json().catch(() => null);
        const message = error && typeof error === 'object' && 'message' in error ? error.message : undefined;
        throw new Error(typeof message === 'string' ? message : '操作を完了できませんでした。');
    }
    return response;
}
