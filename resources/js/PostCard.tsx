import { Link, router, usePage } from '@inertiajs/react';
import { Avatar, AvatarFallback } from '@ui-sdk/react/avatar';
import type { MouseEvent } from 'react';
import type { PostData, SharedProps } from './page-props';
import DiscussionActions from './DiscussionActions';

const dateFormat = new Intl.DateTimeFormat('ja-JP', { dateStyle: 'medium', timeStyle: 'short' });

export default function PostCard({ post, owner, permalink }: { post: PostData; owner: boolean; permalink?: boolean }) {
    const { ownerIdentity } = usePage<SharedProps>().props;
    const href = '/posts/' + post.id;
    const date = <time dateTime={post.created_at}>{dateFormat.format(new Date(post.created_at))}</time>;

    function openPost(event: MouseEvent<HTMLElement>) {
        if (event.defaultPrevented || event.button !== 0 || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
        if (event.target instanceof Element && event.target.closest('a, button, img, input, select, textarea, label, summary, [contenteditable]')) return;
        if (event.currentTarget.ownerDocument.getSelection()?.isCollapsed === false) return;
        router.visit(href);
    }

    return (
        <article className="post-card" data-detail={!permalink} onClick={permalink ? openPost : undefined}>
            <header className="post-author">
                <Avatar className="post-avatar" aria-hidden="true"><AvatarFallback>{ownerIdentity.name[0]}</AvatarFallback></Avatar>
                <div className="author-meta">
                    <strong>{ownerIdentity.name}</strong>
                    <span>{ownerIdentity.handle}</span>
                    {permalink && <><span aria-hidden="true">·</span><Link href={href}>{date}</Link></>}
                </div>
            </header>
            <div className="post-content">
                {post.body && <p className="post-text">{post.body}</p>}
                {post.images.length > 0 && <div className="image-grid" data-count={post.images.length}>
                    {post.images.map((url, index) => (
                        <img key={url} src={url} alt={'添付画像 ' + (index + 1)} loading="lazy" />
                    ))}
                </div>}
                {!permalink && <div className="post-date">{date}</div>}
                <DiscussionActions path={'/posts/' + post.id} activity={post.activity} owner={owner} />
            </div>
        </article>
    );
}
