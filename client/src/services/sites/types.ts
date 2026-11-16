import { Site } from "../../domains/sites.ts";
import {
  AuthError,
  DbError,
  NotFoundError,
  UUID,
} from "../../domains/common.ts";
import { ValidationErrorType } from "../../domains/users.ts";

export interface SiteInput {
  name: string;
  slug: string;
  siteTitle?: string;
  displayName?: string;
  bio?: string;
}

export interface UpdateSiteInput extends SiteInput {
  id: UUID;
}

export type SiteMutationResult =
  | ({ __typename: "Site" } & Site)
  | ({ __typename: "ValidationErrorType" } & ValidationErrorType)
  | ({ __typename: "AuthError" } & AuthError)
  | ({ __typename: "NotFoundError" } & NotFoundError)
  | ({ __typename: "DbError" } & DbError);
