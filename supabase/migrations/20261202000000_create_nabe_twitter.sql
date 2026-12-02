create schema nabe_twitter;
revoke all on schema nabe_twitter from public, anon, authenticated;

create table nabe_twitter.owner (
    singleton boolean primary key default true check (singleton),
    id uuid not null unique,
    passkey jsonb not null
);

create table nabe_twitter.passkey_challenges (
    id uuid primary key,
    session_id text not null,
    ceremony text not null check (ceremony in ('setup', 'sign_in')),
    state jsonb not null,
    expires_at timestamptz not null default (now() + interval '5 minutes'),
    unique (session_id, ceremony)
);
create index passkey_challenges_expires_at on nabe_twitter.passkey_challenges (expires_at);

create table nabe_twitter.sessions (
    id varchar(255) primary key,
    user_id uuid,
    ip_address varchar(45),
    user_agent text,
    payload text not null,
    last_activity timestamp not null
);
create index sessions_last_activity on nabe_twitter.sessions (last_activity);

create table nabe_twitter.posts (
    id uuid primary key,
    -- src/posts.rs の MAX_BODY_CHARS と同じ値
    body text not null check (char_length(body) <= 2000),
    -- src/posts.rs の MAX_IMAGES と同じ値
    image_keys text[] not null check (cardinality(image_keys) <= 4),
    created_at timestamptz not null default now(),
    check (body <> '' or cardinality(image_keys) > 0)
);
create index posts_newest_first on nabe_twitter.posts (created_at desc, id desc);

-- file_size_limit は src/posts.rs の MAX_UPLOAD_BYTES と同じ値
insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values ('post-images', 'post-images', true, 3670016, array['image/jpeg', 'image/png', 'image/webp']);
