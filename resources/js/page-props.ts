export type SharedProps = {
    csrf: string;
    sentryDsn: string | null;
};

export type PostData = {
    id: string;
    body: string;
    images: string[];
    created_at: string;
};

export type TimelineProps = SharedProps & {
    posts: PostData[];
    older: string | null;
    owner: boolean;
};

export type PostProps = SharedProps & {
    post: PostData;
};

export type LoginProps = SharedProps & {
    enrolled: boolean;
    owner: boolean;
};
