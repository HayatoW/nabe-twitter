import { Head, Link } from '@inertiajs/react';
import { Composer, OwnerAccess } from '../OwnerControls';
import PostCard from '../PostCard';

export default function Timeline({ csrf, posts, older, owner, enrolled }) {
    return (
        <main>
            <Head title="nabe-twitter" />
            <h1>nabe-twitter</h1>
            {owner ? <Composer csrf={csrf} /> : <OwnerAccess enrolled={enrolled} csrf={csrf} />}
            <h2>タイムライン</h2>
            {posts.length
                ? posts.map((post) => <PostCard key={post.id} post={post} permalink />)
                : <p>まだ投稿がありません。</p>}
            <nav aria-label="タイムラインのページ移動">
                {older && <Link href={'/?before=' + older}>以前の投稿</Link>}
                {location.search && <Link href="/">最新の投稿</Link>}
            </nav>
        </main>
    );
}
