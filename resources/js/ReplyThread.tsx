import { Link, router, usePage } from '@inertiajs/react';
import { Avatar, AvatarFallback } from '@ui-sdk/react/avatar';
import { useRef, useState, type SubmitEvent } from 'react';
import { Button } from './Button';
import DiscussionActions from './DiscussionActions';
import OwnerAvatar from './OwnerAvatar';
import { useDiscussionAction, writeDiscussion } from './discussion-actions';
import type { ReplyData, ReplyPage, SharedProps } from './page-props';
import { verifyVisitor } from './turnstile';

const dateFormat = new Intl.DateTimeFormat('ja-JP', { dateStyle: 'medium', timeStyle: 'short' });

export function ReplyCard({ reply, owner, returnAfterHide = false }: { reply: ReplyData; owner: boolean; returnAfterHide?: boolean }) {
    const { csrf, ownerIdentity } = usePage<SharedProps>().props;
    const { busy, error, run } = useDiscussionAction();
    const path = '/replies/' + reply.id;
    const byOwner = reply.author_kind === 'owner';
    const name = byOwner ? ownerIdentity.name : reply.display_name ?? '匿名';

    function hide() {
        if (!window.confirm('この返信と、その下の返信を非表示にしますか？')) return;
        void run(async (signal) => {
            await writeDiscussion(path, 'DELETE', csrf, undefined, signal);
            if (returnAfterHide) {
                router.visit(reply.parent_reply_id ? '/replies/' + reply.parent_reply_id : '/posts/' + reply.post_id);
            } else {
                router.reload();
            }
        });
    }

    return (
        <article className="post-card reply-card">
            <header className="post-author">
                {byOwner
                    ? <OwnerAvatar className="post-avatar" />
                    : <Avatar className="post-avatar" aria-hidden="true"><AvatarFallback>{Array.from(name)[0]}</AvatarFallback></Avatar>}
                <div className="author-meta">
                    <strong>{name}</strong>
                    {byOwner ? <span>{ownerIdentity.handle}</span> : reply.display_name && <span>（匿名）</span>}
                    <span aria-hidden="true">·</span>
                    <Link href={path}><time dateTime={reply.created_at}>{dateFormat.format(new Date(reply.created_at))}</time></Link>
                    {owner && <Button type="button" variant="outline" size="sm" disabled={busy} onClick={hide}>非表示</Button>}
                </div>
            </header>
            <div className="post-content">
                <p className="post-text">{reply.body}</p>
                <DiscussionActions path={path} activity={reply.activity} owner={owner} />
                {error && <p className="discussion-error" role="alert">{error}</p>}
            </div>
        </article>
    );
}

export function ReplyComposer({ post, parent, owner }: { post: string; parent?: string; owner: boolean }) {
    const { csrf, turnstileSiteKey } = usePage<SharedProps>().props;
    const slot = useRef<HTMLDivElement>(null);
    const [body, setBody] = useState('');
    const [name, setName] = useState('');
    const { busy, error, run } = useDiscussionAction();
    const length = Array.from(body.trim()).length;
    const limited = length > 280 || Array.from(name.trim()).length > 30;
    const unavailable = !owner && !turnstileSiteKey;

    function submit(event: SubmitEvent<HTMLFormElement>) {
        event.preventDefault();
        if (!length || limited || unavailable) return;
        void run(async (signal) => {
            const token = owner ? undefined : await verifyVisitor(slot.current, turnstileSiteKey, 'reply', signal);
            const response = await writeDiscussion('/posts/' + post + '/replies', 'POST', csrf, {
                body,
                parent_reply_id: parent,
                display_name: owner ? undefined : name,
                token,
            }, signal);
            const { id } = await response.json() as { id: string };
            setBody('');
            setName('');
            router.visit('/replies/' + id);
        });
    }

    return (
        <form id="reply-form" className="owner-form reply-form" onSubmit={submit} aria-label="返信を書く">
            {!owner && <label>表示名（任意、30文字まで）
                <input value={name} onChange={(event) => setName(event.target.value)} placeholder="匿名" disabled={busy || unavailable} />
            </label>}
            <label>返信本文
                <textarea id="reply-body" rows={3} value={body} onChange={(event) => setBody(event.target.value)}
                    aria-describedby="reply-length" disabled={busy || unavailable} />
            </label>
            <div id="reply-length" className="reply-length">{length} / 280文字</div>
            <div ref={slot} />
            <Button type="submit" disabled={busy || unavailable || !length || limited}>返信する</Button>
            {unavailable && <p role="status">現在ボット確認を利用できないため、返信を送信できません。</p>}
            {error && <p role="alert">{error}</p>}
        </form>
    );
}

export function ReplyList({ replies, path, owner }: { replies: ReplyPage; path: string; owner: boolean }) {
    return (
        <section aria-label="返信一覧">
            {replies.items.map((reply) => <ReplyCard key={reply.id} reply={reply} owner={owner} />)}
            {replies.next && <nav className="pagination" aria-label="返信のページ移動">
                <Link href={path + '?after=' + replies.next}>次の返信</Link>
            </nav>}
        </section>
    );
}
