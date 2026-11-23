import { env } from "@/lib/env.ts";
import {
  request,
  resolveAssetUrl,
  resolveContentAssets,
} from "@/lib/graphql.ts";
import type {
  PostConnection,
  PrevNextPost,
  PublicAuthor,
  PublicPost,
  PublicTag,
  TagWithCount,
} from "@/lib/types.ts";

const GET_POSTS_QUERY = `
  query GetPosts(
    $page: Int
    $first: Int
    $tag: String
    $sortBy: PublicPostSortBy
    $sortDirection: SortDirection
  ) {
    posts(
      page: $page
      first: $first
      tag: $tag
      sortBy: $sortBy
      sortDirection: $sortDirection
    ) {
      pageInfo {
        hasNextPage
        hasPreviousPage
      }
      pageNumber
      totalPages
      nodes {
        id
        title
        description
        slug
        coverImage
        content
        firstPublishedAt
        author {
          displayName
        }
        tags {
          name
          slug
        }
      }
    }
  }
`;

const GET_POST_QUERY = `
  query GetPost($id: UUID, $slug: String) {
    post(id: $id, slug: $slug) {
      id
      title
      description
      slug
      coverImage
      content
      firstPublishedAt
      createdAt
      updatedAt
      author {
        id
        displayName
        bio
      }
      tags {
        name
        slug
      }
      prevPost {
        id
        title
        slug
        firstPublishedAt
      }
      nextPost {
        id
        title
        slug
        firstPublishedAt
      }
    }
  }
`;

const GET_AUTHOR_QUERY = `
  query GetAuthor {
    author {
      id
      displayName
      bio
    }
  }
`;

const GET_TAGS_QUERY = `
  query GetTags {
    tags {
      name
      slug
      postCount
    }
  }
`;

const GET_TAG_QUERY = `
  query GetTag($slug: String!) {
    tag(slug: $slug) {
      name
      slug
      postCount
    }
  }
`;

const UUID_RE =
  /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

// uuid -> lookup by id, else by slug
export function postLookupVars(slugOrId: string): {
  id?: string;
  slug?: string;
} {
  return UUID_RE.test(slugOrId) ? { id: slugOrId } : { slug: slugOrId };
}

export function postHref(post: { id: string; slug: string | null }): string {
  return `/posts/${post.slug || post.id}`;
}

export function tagHref(slug: string): string {
  return `/tags/${encodeURIComponent(slug)}`;
}

// raw graphql response shapes (camelCase)
interface RawAuthor {
  id?: string;
  displayName?: string | null;
  bio?: string | null;
}

interface RawSummary {
  id: string;
  title: string;
  slug?: string | null;
  firstPublishedAt?: string | null;
}

interface RawPost extends RawSummary {
  description?: string | null;
  coverImage?: string | null;
  content?: string;
  createdAt?: string;
  updatedAt?: string;
  author?: RawAuthor | null;
  tags?: PublicTag[];
  prevPost?: RawSummary | null;
  nextPost?: RawSummary | null;
}

interface RawConnection {
  pageInfo: PostConnection["pageInfo"];
  nodes: RawPost[];
  pageNumber?: number | null;
  totalPages?: number | null;
}

function mapPrevNext(p: RawSummary | null | undefined): PrevNextPost | null {
  if (!p) return null;
  return {
    id: p.id,
    title: p.title,
    slug: p.slug ?? null,
    first_published_at: p.firstPublishedAt ?? null,
  };
}

export function mapAuthor(a: RawAuthor | null | undefined): PublicAuthor {
  return {
    id: a?.id ?? "",
    display_name: a?.displayName ?? null,
    bio: a?.bio ?? null,
  };
}

export function mapPost(p: RawPost, apiUrl: string): PublicPost {
  return {
    id: p.id,
    title: p.title,
    description: p.description ?? null,
    slug: p.slug ?? null,
    cover_image: resolveAssetUrl(p.coverImage ?? null, apiUrl),
    content: resolveContentAssets(p.content ?? "", apiUrl),
    first_published_at: p.firstPublishedAt ?? null,
    created_at: p.createdAt ?? "",
    updated_at: p.updatedAt ?? "",
    author: mapAuthor(p.author),
    tags: p.tags ?? [],
    prev_post: mapPrevNext(p.prevPost),
    next_post: mapPrevNext(p.nextPost),
  };
}

export async function getPosts({
  page,
  first,
  tag,
  sortBy,
  sortDirection,
}: {
  page?: number;
  first?: number;
  tag?: string;
  // backend default: CREATED_AT DESC
  sortBy?: "CREATED_AT" | "UPDATED_AT" | "TITLE" | "FIRST_PUBLISHED_AT";
  sortDirection?: "ASC" | "DESC";
} = {}): Promise<PostConnection> {
  const data = await request<{ posts: RawConnection }>(GET_POSTS_QUERY, {
    page,
    first,
    tag,
    sortBy,
    sortDirection,
  });
  const { apiUrl } = env();
  return {
    pageInfo: data.posts.pageInfo,
    nodes: data.posts.nodes.map((p) => mapPost(p, apiUrl)),
    pageNumber: data.posts.pageNumber ?? null,
    totalPages: data.posts.totalPages ?? null,
  };
}

export async function getPost(slugOrId: string): Promise<PublicPost | null> {
  const data = await request<{ post: RawPost | null }>(
    GET_POST_QUERY,
    postLookupVars(slugOrId),
  );
  return data.post ? mapPost(data.post, env().apiUrl) : null;
}

export async function getAuthor(): Promise<PublicAuthor> {
  const data = await request<{ author: RawAuthor | null }>(GET_AUTHOR_QUERY);
  return mapAuthor(data.author);
}

/** Tags with >=1 published post, name asc. */
export async function getTags(): Promise<TagWithCount[]> {
  const data = await request<{
    tags: { name: string; slug: string; postCount: number }[];
  }>(GET_TAGS_QUERY);
  return data.tags.map((t) => ({
    name: t.name,
    slug: t.slug,
    post_count: t.postCount,
  }));
}

/** null if unknown or no published posts. */
export async function getTag(slug: string): Promise<TagWithCount | null> {
  const data = await request<{
    tag: { name: string; slug: string; postCount: number } | null;
  }>(GET_TAG_QUERY, { slug });
  const t = data.tag;
  return t ? { name: t.name, slug: t.slug, post_count: t.postCount } : null;
}

/** Most posts first; ties keep input (name) order. */
export function byPostCount(tags: TagWithCount[]): TagWithCount[] {
  return [...tags].sort((a, b) => b.post_count - a.post_count);
}
