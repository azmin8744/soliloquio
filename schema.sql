create table posts (
    id uuid primary key,
    title text not null,
    markdown_content text,
    description text,
    slug text,
    cover_image text,
    user_id uuid not null,
    site_id uuid not null,
    is_published boolean default false not null,
    first_published_at timestamp,
    created_at timestamp default current_timestamp not null,
    updated_at timestamp default current_timestamp not null
);

create table users (
    id uuid primary key,
    email text not null unique,
    password text not null,
    email_verified_at timestamp,
    created_at timestamp default current_timestamp,
    updated_at timestamp default current_timestamp
);

create table sites (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users(id) on delete cascade,
    name text not null,
    slug text not null,
    site_title text,
    display_name text,
    bio text,
    created_at timestamp default current_timestamp not null,
    updated_at timestamp default current_timestamp not null
);
create unique index idx_sites_user_slug on sites (user_id, slug);

create table refresh_tokens (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users(id) on delete cascade,
    token_hash varchar(255) unique not null,
    expires_at timestamp not null,
    device_info varchar(255),
    created_at timestamp not null default current_timestamp,
    last_used_at timestamp
);

create type token_kind as enum ('password_reset', 'email_verification');

create table verification_tokens (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users(id) on delete cascade,
    token_hash varchar(255) not null,
    kind token_kind not null,
    expires_at timestamp not null,
    used_at timestamp,
    created_at timestamp default current_timestamp not null
);
-- Indexes for efficient queries and cleanup
create index idx_refresh_tokens_user_id on refresh_tokens(user_id);
create index idx_refresh_tokens_token_hash on refresh_tokens(token_hash);
create index idx_refresh_tokens_expires_at on refresh_tokens(expires_at);

alter table posts add constraint fk_user_id foreign key (user_id) references users (id);
alter table posts add constraint fk_posts_site foreign key (site_id) references sites (id);

create index idx_posts_site_pagination on posts (site_id, created_at desc, id desc);
create index idx_posts_site_updated_at on posts (site_id, updated_at desc, id desc);
create index idx_posts_site_title on posts (site_id, title asc, id asc);
create index idx_posts_site_first_published on posts (site_id, first_published_at desc, id desc) where first_published_at is not null;
create unique index idx_posts_site_slug on posts (site_id, slug);

create index idx_vt_token_hash on verification_tokens(token_hash);
create index idx_vt_user_id on verification_tokens(user_id);

create table api_keys (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users(id) on delete cascade,
    site_id uuid not null,
    key_hash varchar(255) not null unique,
    label text not null,
    last_used_at timestamp,
    created_at timestamp default current_timestamp not null
);
create index idx_api_keys_site on api_keys(site_id);
alter table api_keys add constraint fk_api_keys_site foreign key (site_id) references sites (id) on delete cascade;

CREATE TABLE assets (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    original_filename TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes BIGINT NOT NULL,
    created_at TIMESTAMP DEFAULT current_timestamp NOT NULL
);
CREATE INDEX idx_assets_user_id ON assets(user_id, created_at DESC);

CREATE EXTENSION IF NOT EXISTS pg_search;
CREATE EXTENSION IF NOT EXISTS pg_ivm;
CREATE EXTENSION IF NOT EXISTS vector;
CREATE EXTENSION IF NOT EXISTS postgis;
CREATE EXTENSION IF NOT EXISTS postgis_topology;
CREATE EXTENSION IF NOT EXISTS fuzzystrmatch;
CREATE EXTENSION IF NOT EXISTS "postgis_tiger_geocoder";
-- BM25 full-text search index (ParadeDB)
CREATE INDEX posts_search_idx ON posts
USING bm25(id, title, markdown_content, description)
WITH (
    key_field = 'id',
    text_fields = '{"title": {"tokenizer": {"type": "icu"}}, "markdown_content": {"tokenizer": {"type": "icu"}}, "description": {"tokenizer": {"type": "icu"}}}'
);

create table tags (
    id uuid primary key default gen_random_uuid(),
    site_id uuid not null references sites(id) on delete cascade,
    name text not null,
    slug text not null,
    created_at timestamp default current_timestamp not null
);
create unique index idx_tags_site_slug on tags (site_id, slug);
create unique index idx_tags_site_name on tags (site_id, name);

create table post_tags (
    post_id uuid not null references posts(id) on delete cascade,
    tag_id uuid not null references tags(id) on delete cascade,
    primary key (post_id, tag_id)
);
create index idx_post_tags_tag on post_tags (tag_id, post_id);

create table webhooks (
    id uuid primary key default gen_random_uuid(),
    site_id uuid not null,
    url text not null,
    secret text not null,
    enabled boolean not null default true,
    headers jsonb not null default '[]',
    created_at timestamp default current_timestamp not null,
    updated_at timestamp default current_timestamp not null
);
create index idx_webhooks_site on webhooks(site_id);
alter table webhooks add constraint fk_webhooks_site foreign key (site_id) references sites (id) on delete cascade;

create type webhook_delivery_status as enum ('pending', 'succeeded', 'failed');

create table webhook_deliveries (
    id uuid primary key default gen_random_uuid(),
    webhook_id uuid not null,
    event_type text not null,
    payload jsonb not null,
    status webhook_delivery_status not null default 'pending',
    attempts integer not null default 0,
    next_attempt_at timestamp not null,
    last_status_code integer,
    last_error text,
    delivered_at timestamp,
    created_at timestamp default current_timestamp not null
);
create index idx_webhook_deliveries_due on webhook_deliveries(next_attempt_at) where status = 'pending';
create index idx_webhook_deliveries_webhook on webhook_deliveries(webhook_id, created_at desc);
alter table webhook_deliveries add constraint fk_webhook_deliveries_webhook foreign key (webhook_id) references webhooks (id) on delete cascade;
