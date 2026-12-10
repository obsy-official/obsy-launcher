export interface ParsedLauncherError {
  code?: string;
  message: string;
  retryable: boolean;
  requiredMb?: number;
  availableMb?: number;
}

export function parseLauncherError(error: unknown): ParsedLauncherError {
  if (typeof error === "object" && error !== null) {
    const obj = error as Record<string, unknown>;
    if (typeof obj.message === "string") {
      return {
        code: typeof obj.code === "string" ? obj.code : undefined,
        message: obj.message,
        retryable: Boolean(obj.retryable),
        requiredMb:
          typeof obj.requiredMb === "number" ? obj.requiredMb : undefined,
        availableMb:
          typeof obj.availableMb === "number" ? obj.availableMb : undefined,
      };
    }
  }
  if (error instanceof Error) {
    return { message: error.message, retryable: false };
  }
  if (typeof error === "string") {
    try {
      const parsed = JSON.parse(error) as unknown;
      if (typeof parsed === "object" && parsed !== null) {
        return parseLauncherError(parsed);
      }
    } catch {
      return { message: error, retryable: false };
    }
    return { message: error, retryable: false };
  }
  return { message: String(error), retryable: false };
}
