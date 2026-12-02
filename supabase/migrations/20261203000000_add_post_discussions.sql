create table nabe_twitter.post_likes (
    post_id uuid not null references nabe_twitter.posts(id) on delete cascade,
    browser_key uuid not null,
    liked_by_owner boolean not null default false,
    created_at timestamptz not null default now(),
    primary key (post_id, browser_key)
);

create table nabe_twitter.post_replies (
    id uuid primary key,
    post_id uuid not null references nabe_twitter.posts(id) on delete cascade,
    parent_reply_id uuid,
    author_kind text not null default 'guest' check (author_kind in ('guest', 'owner')),
    browser_key uuid,
    display_name text check (display_name is null or char_length(display_name) between 1 and 30),
    body text not null check (char_length(body) between 1 and 280),
    hidden_at timestamptz,
    created_at timestamptz not null default now(),
    unique (post_id, id),
    foreign key (post_id, parent_reply_id) references nabe_twitter.post_replies(post_id, id) on delete cascade,
    check (parent_reply_id is distinct from id),
    check (
        (author_kind = 'guest' and browser_key is not null) or
        (author_kind = 'owner' and browser_key is null and display_name is null)
    )
);
create index post_replies_visible on nabe_twitter.post_replies(post_id, created_at, id) where hidden_at is null;
create index post_replies_by_parent on nabe_twitter.post_replies(parent_reply_id, created_at, id);
create index post_replies_by_guest on nabe_twitter.post_replies(browser_key, created_at) where browser_key is not null;

create table nabe_twitter.reply_likes (
    reply_id uuid not null references nabe_twitter.post_replies(id) on delete cascade,
    browser_key uuid not null,
    liked_by_owner boolean not null default false,
    created_at timestamptz not null default now(),
    primary key (reply_id, browser_key)
);

create table nabe_twitter.turnstile_claims (
    token_digest bytea primary key,
    created_at timestamptz not null default now()
);
create index turnstile_claims_created_at on nabe_twitter.turnstile_claims(created_at);

revoke all on nabe_twitter.post_likes, nabe_twitter.post_replies, nabe_twitter.reply_likes,
    nabe_twitter.turnstile_claims from public, anon, authenticated;
