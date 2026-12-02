import type { Database } from './types/database';

export type SharedProps = {
    csrf: string;
    sentryDsn: string | null;
};

type PostRow = Database['nabe_twitter']['Tables']['posts']['Row'];

export type PostData = Pick<PostRow, 'id' | 'body' | 'created_at'> & {
    images: PostRow['image_keys'];
};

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
};

export type LoginProps = SharedProps & {
    enrolled: boolean;
    owner: boolean;
};
