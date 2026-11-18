import { getGraphQLClient } from "../../utils/graphql_client.ts";
import { Site } from "../../domains/sites.ts";
import { UUID } from "../../domains/common.ts";
import { SiteInput, SiteMutationResult, UpdateSiteInput } from "./types.ts";

const SITE_FIELDS = `id name slug siteTitle displayName bio createdAt updatedAt`;

const SITE_RESULT = `
  __typename
  ... on Site { ${SITE_FIELDS} }
  ... on ValidationErrorType { message }
  ... on AuthError { message }
  ... on NotFoundError { message }
  ... on DbError { message }
`;

const SITES_QUERY = `query Sites { sites { ${SITE_FIELDS} } }`;

const SITE_QUERY = `query Site($id: UUID!) { site(id: $id) { ${SITE_FIELDS} } }`;

const CREATE_SITE_MUTATION = `
  mutation CreateSite($input: CreateSiteInput!) {
    createSite(input: $input) { ${SITE_RESULT} }
  }
`;

const UPDATE_SITE_MUTATION = `
  mutation UpdateSite($input: UpdateSiteInput!) {
    updateSite(input: $input) { ${SITE_RESULT} }
  }
`;

export async function getSites(): Promise<Site[]> {
  const data = await getGraphQLClient().request<{ sites: Site[] }>(SITES_QUERY);
  return data.sites;
}

export async function getSite(id: UUID): Promise<Site | null> {
  const data = await getGraphQLClient().request<{ site: Site | null }>(
    SITE_QUERY,
    { id },
  );
  return data.site;
}

export async function createSite(
  input: SiteInput,
): Promise<SiteMutationResult> {
  const data = await getGraphQLClient().request<{
    createSite: SiteMutationResult;
  }>(CREATE_SITE_MUTATION, { input });
  return data.createSite;
}

export async function updateSite(
  input: UpdateSiteInput,
): Promise<SiteMutationResult> {
  const data = await getGraphQLClient().request<{
    updateSite: SiteMutationResult;
  }>(UPDATE_SITE_MUTATION, { input });
  return data.updateSite;
}
