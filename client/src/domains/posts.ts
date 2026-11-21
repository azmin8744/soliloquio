import { NaiveDateTime, UUID } from "./common.ts";
import { Tag } from "./tags.ts";

export interface Post {
  id: UUID;
  title: string;
  isPublished: boolean;
  firstPublishedAt?: NaiveDateTime;
  createdAt?: NaiveDateTime;
  updatedAt?: NaiveDateTime;
  markdownContent: string;
  content: string;
  description?: string;
  slug?: string;
  coverImage?: string;
  tags?: Tag[];
}

export interface DeletedPost {
  id: UUID;
}
