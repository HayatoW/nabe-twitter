import { Head, Link } from '@inertiajs/react';
import PostCard from '../PostCard';

export default function Post({ post }) {
    return (
        <main>
            <Head title="投稿 · nabe-twitter" />
            <p><Link href="/">タイムラインに戻る</Link></p>
            <h1>投稿</h1>
            <PostCard post={post} />
        </main>
    );
}
