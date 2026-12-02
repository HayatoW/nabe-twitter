import { Head } from '@inertiajs/react';
import FeedLayout from '../FeedLayout';
import PostCard from '../PostCard';
import { ReplyCard, ReplyComposer, ReplyList } from '../ReplyThread';
import type { ReplyProps } from '../page-props';

export default function Reply({ post, ancestors, reply, replies, owner }: ReplyProps) {
    return (
        <FeedLayout title="返信">
            <Head title="返信 · nabe-twitter" />
            <section aria-label="返信元">
                <PostCard post={post} owner={owner} permalink />
                {ancestors.map((entry) => <ReplyCard key={entry.id} reply={entry} owner={owner} returnAfterHide />)}
            </section>
            <ReplyCard reply={reply} owner={owner} returnAfterHide />
            <ReplyComposer key={reply.id} post={post.id} parent={reply.id} owner={owner} />
            <ReplyList replies={replies} path={'/replies/' + reply.id} owner={owner} />
        </FeedLayout>
    );
}
