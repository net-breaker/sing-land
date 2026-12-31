export const PRIVILEGE_REQUIRED_PREFIX = "PRIVILEGE_REQUIRED:";

export interface StructuredAppError {
  code: string;
  message?: string;
  reasons?: string;
}

/**
 * Extracts a human-readable error message from an unknown thrown value.
 */
export function formatError(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "object" && err !== null && "message" in err && typeof err.message === "string") {
    return err.message;
  }
  return String(err);
}

/**
 * Returns true if an IPC error indicates that privileged elevation is required.
 * Supports both structured `{ code: "PRIVILEGE_REQUIRED" }` errors and legacy string prefixes.
 */
export function isPrivilegeRequiredError(err: unknown): boolean {
  if (typeof err === "object" && err !== null && "code" in err && err.code === "PRIVILEGE_REQUIRED") {
    return true;
  }
  return formatError(err).startsWith(PRIVILEGE_REQUIRED_PREFIX);
}
