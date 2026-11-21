import { NaiveDateTime, UUID } from "./common.ts";

export interface Tag {
  id: UUID;
  name: string;
  slug: string;
  createdAt?: NaiveDateTime;
}
