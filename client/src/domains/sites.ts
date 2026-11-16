import { NaiveDateTime, UUID } from "./common.ts";

export interface Site {
  id: UUID;
  name: string;
  slug: string;
  siteTitle?: string | null;
  displayName?: string | null;
  bio?: string | null;
  createdAt: NaiveDateTime;
  updatedAt: NaiveDateTime;
}
