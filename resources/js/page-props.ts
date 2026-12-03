import type { Database } from './types/database';

export type SharedProps = {
    csrf: string;
    sentryDsn: string | null;
    ownerIdentity: { name: string; handle: string; avatar: string | null };
    guestVerified: boolean;
    turnstileSiteKey: string | null;
};

type PostRow = Database['nabe_twitter']['Tables']['posts']['Row'];
type ReplyRow = Database['nabe_twitter']['Tables']['post_replies']['Row'];

export type Activity = { likes: number; replies: number; liked: boolean; liked_by_owner: boolean };

export type PostData = Pick<PostRow, 'id' | 'body' | 'created_at'> & {
    images: PostRow['image_keys'];
    activity: Activity;
};

export type ReplyData = Pick<ReplyRow, 'id' | 'post_id' | 'parent_reply_id' | 'author_kind' | 'display_name' | 'body' | 'created_at'> & {
    activity: Activity;
};

export type ReplyPage = { items: ReplyData[]; next: ReplyRow['id'] | null };

export type TimelineProps = SharedProps & {
    posts: PostData[];
    older: PostRow['id'] | null;
    owner: boolean;
    limits: {
        maxBodyChars: number;
        maxImages: number;
        maxUploadBytes: number;
    };
};

export type PostProps = SharedProps & {
    post: PostData;
    owner: boolean;
    replies: ReplyPage;
};

export type ReplyProps = PostProps & {
    ancestors: ReplyData[];
    reply: ReplyData;
};

export type LoginProps = SharedProps & {
    enrolled: boolean;
    owner: boolean;
};
