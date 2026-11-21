import { UUID } from "../../domains/common.ts";
import { DeletedPost, Post } from "../../domains/posts.ts";
import { AuthError, DbError, NotFoundError } from "../../domains/common.ts";
import { ValidationErrorType } from "../../domains/users.ts";

export interface PageInfo {
  hasNextPage: boolean;
  endCursor: string | null;
}

export interface PostConnection {
  pageInfo: PageInfo;
  nodes: Post[];
}

export interface AddPostInput {
  siteId: UUID;
  title: string;
  content: string;
  isPublished?: boolean;
  description?: string;
  slug?: string;
  coverImage?: string;
  tagNames?: string[];
}

export interface UpdatePostInput {
  id: UUID;
  title: string;
  content: string;
  isPublished?: boolean;
  description?: string;
  slug?: string;
  coverImage?: string;
  tagNames?: string[];
}

export interface DeletePostInput {
  id: UUID;
}

export type PostMutationResult =
  | Post
  | DeletedPost
  | DbError
  | AuthError
  | ValidationErrorType
  | NotFoundError;

export type PostSortBy = "CREATED_AT" | "UPDATED_AT" | "TITLE";
export type SortDirection = "ASC" | "DESC";
export interface PostSortParams {
  sortBy: PostSortBy;
  sortDirection: SortDirection;
}
