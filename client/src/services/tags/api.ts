import { getGraphQLClient } from "../../utils/graphql_client.ts";
import { Tag } from "../../domains/tags.ts";
import { UUID } from "../../domains/common.ts";
import { TagMutationResult } from "./types.ts";

const TAG_FIELDS = `id name slug createdAt`;

const TAG_RESULT = `
  __typename
  ... on Tag { ${TAG_FIELDS} }
  ... on DeletedTag { id }
  ... on ValidationErrorType { message }
  ... on AuthError { message }
  ... on NotFoundError { message }
  ... on DbError { message }
`;

const TAGS_QUERY = `query Tags($siteId: UUID!) { tags(siteId: $siteId) { ${TAG_FIELDS} } }`;

const RENAME_TAG_MUTATION = `
  mutation RenameTag($input: RenameTagInput!) {
    renameTag(input: $input) { ${TAG_RESULT} }
  }
`;

const DELETE_TAG_MUTATION = `
  mutation DeleteTag($input: DeleteTagInput!) {
    deleteTag(input: $input) { ${TAG_RESULT} }
  }
`;

export async function getTags(siteId: UUID): Promise<Tag[]> {
  const data = await getGraphQLClient().request<{ tags: Tag[] }>(TAGS_QUERY, {
    siteId,
  });
  return data.tags;
}

export async function renameTag(
  id: UUID,
  name: string,
): Promise<TagMutationResult> {
  const data = await getGraphQLClient().request<{
    renameTag: TagMutationResult;
  }>(RENAME_TAG_MUTATION, { input: { id, name } });
  return data.renameTag;
}

export async function deleteTag(id: UUID): Promise<TagMutationResult> {
  const data = await getGraphQLClient().request<{
    deleteTag: TagMutationResult;
  }>(DELETE_TAG_MUTATION, { input: { id } });
  return data.deleteTag;
}
