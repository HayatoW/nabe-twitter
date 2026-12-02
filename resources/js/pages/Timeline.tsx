import { Head, Link } from '@inertiajs/react';
import { Composer } from '../OwnerControls';
import PostCard from '../PostCard';
import FeedLayout from '../FeedLayout';
import type { TimelineProps } from '../page-props';

export default function Timeline({ csrf, posts, older, owner, limits }: TimelineProps) {
    return (
        <FeedLayout title="タイムライン">
            <Head title="nabe-twitter" />
            <div className="feed-tab"><span>投稿</span></div>
            {owner && <Composer csrf={csrf} limits={limits} />}
            {posts.length
                ? posts.map((post) => <PostCard key={post.id} post={post} owner={owner} permalink />)
                : <p className="feed-empty">まだ投稿がありません。</p>}
            {(older || location.search) && <nav className="pagination" aria-label="タイムラインのページ移動">
                {older && <Link href={'/?before=' + older}>以前の投稿</Link>}
                {location.search && <Link href="/">最新の投稿</Link>}
            </nav>}
        </FeedLayout>
    );
}
