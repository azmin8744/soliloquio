import { env } from "@/lib/env.ts";
import { request, resolveAssetUrl } from "@/lib/graphql.ts";
import type {
  PostConnection,
  PrevNextPost,
  PublicAuthor,
  PublicPost,
} from "@/lib/types.ts";

const GET_POSTS_QUERY = `
  query GetPosts($page: Int, $first: Int) {
    posts(page: $page, first: $first) {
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

const UUID_RE =
  /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

// uuid -> lookup by id, else by slug
export function postLookupVars(
  slugOrId: string,
): { id?: string; slug?: string } {
  return UUID_RE.test(slugOrId) ? { id: slugOrId } : { slug: slugOrId };
}

export function postHref(post: { id: string; slug: string | null }): string {
  return `/posts/${post.slug || post.id}`;
}

// raw graphql response shapes, untyped
type Raw = any;

function mapPrevNext(p: Raw): PrevNextPost | null {
  if (!p) return null;
  return {
    id: p.id,
    title: p.title,
    slug: p.slug ?? null,
    first_published_at: p.firstPublishedAt ?? null,
  };
}

export function mapAuthor(a: Raw): PublicAuthor {
  return {
    id: a?.id ?? "",
    display_name: a?.displayName ?? null,
    bio: a?.bio ?? null,
  };
}

export function mapPost(p: Raw, apiUrl: string): PublicPost {
  return {
    id: p.id,
    title: p.title,
    description: p.description ?? null,
    slug: p.slug ?? null,
    cover_image: resolveAssetUrl(p.coverImage ?? null, apiUrl),
    content: p.content ?? "",
    first_published_at: p.firstPublishedAt ?? null,
    created_at: p.createdAt ?? "",
    updated_at: p.updatedAt ?? "",
    author: mapAuthor(p.author),
    prev_post: mapPrevNext(p.prevPost),
    next_post: mapPrevNext(p.nextPost),
  };
}

export async function getPosts(
  { page, first }: { page?: number; first?: number } = {},
): Promise<PostConnection> {
  const data = await request<{ posts: Raw }>(GET_POSTS_QUERY, {
    page,
    first,
  });
  const { apiUrl } = env();
  return {
    pageInfo: data.posts.pageInfo,
    nodes: data.posts.nodes.map((p: Raw) => mapPost(p, apiUrl)),
    pageNumber: data.posts.pageNumber ?? null,
    totalPages: data.posts.totalPages ?? null,
  };
}

export async function getPost(slugOrId: string): Promise<PublicPost | null> {
  const data = await request<{ post: Raw | null }>(
    GET_POST_QUERY,
    postLookupVars(slugOrId),
  );
  return data.post ? mapPost(data.post, env().apiUrl) : null;
}

export async function getAuthor(): Promise<PublicAuthor> {
  const data = await request<{ author: Raw }>(GET_AUTHOR_QUERY);
  return mapAuthor(data.author);
}
