// GraphQL queries are just strings, no special library needed
import { getGraphQLClient } from "../../utils/graphql_client.ts";
import {
  ApiKey,
  ChangePasswordInput,
  SignInInput,
  SignUpInput,
  UpdateUserInput,
  UserMutationResult,
} from "./types.ts";
import { User } from "../../domains/users.ts";

const SIGN_UP_MUTATION = `
  mutation SignUp($input: SignUpInput!) {
    signUp(input: $input) {
      ... on AuthorizedUser {
        token
        refreshToken
      }
      ... on ValidationErrorType {
        message
      }
      ... on DbError {
        message
      }
      ... on AuthError {
        message
      }
    }
  }
`;

const SIGN_IN_MUTATION = `
  mutation SignIn($input: SignInInput!) {
    signIn(input: $input) {
      ... on AuthorizedUser {
        token
        refreshToken
      }
      ... on ValidationErrorType {
        message
      }
      ... on DbError {
        message
      }
      ... on AuthError {
        message
      }
    }
  }
`;

const CHANGE_PASSWORD_MUTATION = `
  mutation ChangePassword($input: ChangePasswordInput!) {
    changePassword(input: $input) {
      ... on PasswordChangeSuccess {
        message
      }
      ... on ValidationErrorType {
        message
      }
      ... on DbError {
        message
      }
      ... on AuthError {
        message
      }
    }
  }
`;

const UPDATE_USER_MUTATION = `
  mutation UpdateUser($input: UpdateUserInput!) {
    updateUser(input: $input) {
      ... on User { id email }
      ... on ValidationErrorType { message }
      ... on AuthError { message }
      ... on DbError { message }
    }
  }
`;

const CREATE_API_KEY_MUTATION = `
  mutation CreateApiKey($siteId: UUID!, $label: String!) {
    createApiKey(siteId: $siteId, label: $label) {
      ... on CreateApiKeyResult { id label rawKey }
      ... on AuthError { message }
      ... on NotFoundError { message }
      ... on DbError { message }
    }
  }
`;

const REVOKE_API_KEY_MUTATION = `
  mutation RevokeApiKey($id: UUID!) {
    revokeApiKey(id: $id) {
      ... on RevokeApiKeyResult { id }
      ... on AuthError { message }
      ... on DbError { message }
    }
  }
`;

const API_KEYS_QUERY = `
  query ApiKeys($siteId: UUID!) {
    apiKeys(siteId: $siteId) { id label lastUsedAt createdAt }
  }
`;

const FORGOT_PASSWORD_MUTATION = `
  mutation ForgotPassword($email: String!) {
    forgotPassword(email: $email) {
      ... on PasswordResetSuccess { message }
      ... on DbError { message }
    }
  }
`;

const RESET_PASSWORD_MUTATION = `
  mutation ResetPassword($token: String!, $newPassword: String!) {
    resetPassword(token: $token, newPassword: $newPassword) {
      __typename
      ... on PasswordChangeSuccess { message }
      ... on ValidationErrorType { message }
      ... on AuthError { message }
      ... on DbError { message }
    }
  }
`;

const VERIFY_EMAIL_MUTATION = `
  mutation VerifyEmail($token: String!) {
    verifyEmail(token: $token) {
      __typename
      ... on EmailVerifySuccess { message }
      ... on AuthError { message }
      ... on DbError { message }
    }
  }
`;

const RESEND_VERIFICATION_MUTATION = `
  mutation ResendVerificationEmail {
    resendVerificationEmail {
      ... on EmailVerifySuccess { message }
      ... on AuthError { message }
    }
  }
`;

const ME_QUERY = `
  query Me {
    me {
      id
      email
      emailVerifiedAt
      createdAt
      updatedAt
    }
  }
`;

export async function signUp(input: SignUpInput): Promise<UserMutationResult> {
  const client = getGraphQLClient();
  const data = await client.request<{ signUp: UserMutationResult }>(
    SIGN_UP_MUTATION,
    { input },
  );
  return data.signUp;
}

export async function signIn(input: SignInInput): Promise<UserMutationResult> {
  const client = getGraphQLClient();
  const data = await client.request<{ signIn: UserMutationResult }>(
    SIGN_IN_MUTATION,
    { input },
  );
  return data.signIn;
}

export async function changePassword(
  input: ChangePasswordInput,
): Promise<UserMutationResult> {
  const client = getGraphQLClient();
  const data = await client.request<{ changePassword: UserMutationResult }>(
    CHANGE_PASSWORD_MUTATION,
    { input },
  );
  return data.changePassword;
}

export async function updateUser(
  input: UpdateUserInput,
): Promise<UserMutationResult> {
  const client = getGraphQLClient();
  const data = await client.request<{ updateUser: UserMutationResult }>(
    UPDATE_USER_MUTATION,
    { input },
  );
  return data.updateUser;
}

export async function forgotPassword(
  email: string,
): Promise<UserMutationResult> {
  const client = getGraphQLClient();
  const data = await client.request<{ forgotPassword: UserMutationResult }>(
    FORGOT_PASSWORD_MUTATION,
    { email },
  );
  return data.forgotPassword;
}

export async function resetPassword(
  token: string,
  newPassword: string,
): Promise<UserMutationResult> {
  const client = getGraphQLClient();
  const data = await client.request<{ resetPassword: UserMutationResult }>(
    RESET_PASSWORD_MUTATION,
    { token, newPassword },
  );
  return data.resetPassword;
}

export async function verifyEmail(token: string): Promise<UserMutationResult> {
  const client = getGraphQLClient();
  const data = await client.request<{ verifyEmail: UserMutationResult }>(
    VERIFY_EMAIL_MUTATION,
    { token },
  );
  return data.verifyEmail;
}

export async function resendVerificationEmail(): Promise<UserMutationResult> {
  const client = getGraphQLClient();
  const data = await client.request<{
    resendVerificationEmail: UserMutationResult;
  }>(RESEND_VERIFICATION_MUTATION);
  return data.resendVerificationEmail;
}

export async function getMe(): Promise<User | null> {
  const client = getGraphQLClient();
  try {
    const data = await client.request<{ me: User }>(ME_QUERY);
    return data.me;
  } catch (_error) {
    return null;
  }
}

export async function getApiKeys(siteId: string): Promise<ApiKey[]> {
  const client = getGraphQLClient();
  const data = await client.request<{ apiKeys: ApiKey[] }>(API_KEYS_QUERY, {
    siteId,
  });
  return data.apiKeys;
}

export async function createApiKey(
  siteId: string,
  label: string,
): Promise<UserMutationResult> {
  const client = getGraphQLClient();
  const data = await client.request<{ createApiKey: UserMutationResult }>(
    CREATE_API_KEY_MUTATION,
    { siteId, label },
  );
  return data.createApiKey;
}

export async function revokeApiKey(id: string): Promise<UserMutationResult> {
  const client = getGraphQLClient();
  const data = await client.request<{ revokeApiKey: UserMutationResult }>(
    REVOKE_API_KEY_MUTATION,
    { id },
  );
  return data.revokeApiKey;
}
