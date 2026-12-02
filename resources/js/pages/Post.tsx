import { Head } from '@inertiajs/react';
import PostCard from '../PostCard';
import FeedLayout from '../FeedLayout';
import type { PostProps } from '../page-props';

export default function Post({ post }: PostProps) {
    return (
        <FeedLayout title="投稿">
            <Head title="投稿 · nabe-twitter" />
            <PostCard post={post} />
        </FeedLayout>
    );
}
