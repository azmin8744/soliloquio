export type UUID = string;
export type NaiveDateTime = string;

export interface AuthError {
  message: string;
}

export interface DbError {
  message: string;
}

export interface NotFoundError {
  message: string;
}
