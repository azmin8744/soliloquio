import { Tag } from "../../domains/tags.ts";
import { UUID } from "../../domains/common.ts";

interface Message {
  message: string;
}

export type TagMutationResult =
  | ({ __typename: "Tag" } & Tag)
  | { __typename: "DeletedTag"; id: UUID }
  | ({
      __typename:
        "ValidationErrorType" | "AuthError" | "NotFoundError" | "DbError";
    } & Message);
