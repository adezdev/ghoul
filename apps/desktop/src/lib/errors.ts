export function errorMessage(cause: unknown, fallback: string): string {
  if (typeof cause === "string" && cause.trim().length > 0) {
    return cause;
  }
  if (cause instanceof Error && cause.message.length > 0) {
    return cause.message;
  }
  return fallback;
}
