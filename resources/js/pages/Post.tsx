import { Head } from '@inertiajs/react';
import PostCard from '../PostCard';
import FeedLayout from '../FeedLayout';
import { ReplyComposer, ReplyList } from '../ReplyThread';
import type { PostProps } from '../page-props';

export default function Post({ post, owner, replies }: PostProps) {
    return (
        <FeedLayout title="投稿">
            <Head title="投稿 · nabe-twitter" />
            <PostCard post={post} owner={owner} />
            <ReplyComposer post={post.id} owner={owner} />
            <ReplyList replies={replies} path={'/posts/' + post.id} owner={owner} />
        </FeedLayout>
    );
}
