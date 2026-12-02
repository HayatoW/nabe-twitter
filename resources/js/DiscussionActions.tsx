import { router, usePage } from '@inertiajs/react';
import { Heart, MessageCircle } from 'lucide-react';
import { useRef } from 'react';
import type { Activity, SharedProps } from './page-props';
import { useDiscussionAction, writeDiscussion } from './discussion-actions';
import { verifyVisitor } from './turnstile';

export default function DiscussionActions({ path, activity, owner }: { path: string; activity: Activity; owner: boolean }) {
    const { csrf, guestVerified, ownerIdentity, turnstileSiteKey } = usePage<SharedProps>().props;
    const slot = useRef<HTMLDivElement>(null);
    const { busy, error, run } = useDiscussionAction();

    function like() {
        void run(async (signal) => {
            const token = owner || guestVerified ? undefined : await verifyVisitor(slot.current, turnstileSiteKey, 'like', signal);
            await writeDiscussion(path + '/like', activity.liked ? 'DELETE' : 'PUT', csrf, { token }, signal);
            router.reload();
        });
    }

    function reply() {
        const input = document.getElementById('reply-body');
        if (input && window.location.pathname === path) input.focus();
        else router.visit(path + '#reply-form');
    }

    return (
        <>
            <div className="discussion-actions">
                <button type="button" className="discussion-action" onClick={reply} aria-label={`返信 ${activity.replies}件`}>
                    <MessageCircle aria-hidden="true" />{activity.replies}
                </button>
                <button
                    type="button" className="discussion-action discussion-like" onClick={like} disabled={busy || (!owner && !turnstileSiteKey)}
                    aria-label={`いいね ${activity.likes}件`} aria-pressed={activity.liked}
                >
                    <Heart aria-hidden="true" />{activity.likes}
                </button>
                {activity.liked_by_owner && <span className="discussion-owner-like">{ownerIdentity.name}がいいね</span>}
            </div>
            <div ref={slot} />
            {error && <p className="discussion-error" role="alert">{error}</p>}
        </>
    );
}
