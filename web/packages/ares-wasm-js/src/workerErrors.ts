import type { SliceFailure } from "./toolpaths.js";

/** The visible message of an error without a nested `Error:` prefix. */
export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  return String(error);
}

/** The structured slice failure carried by a wasm rejection, if any. */
export function failureOf(error: unknown): SliceFailure | undefined {
  if (!(error instanceof Error) || !("failure" in error)) return undefined;
  const raw = (error as Error & { failure?: unknown }).failure;
  if (typeof raw !== "string") return undefined;
  try {
    return JSON.parse(raw) as SliceFailure;
  } catch {
    return undefined;
  }
}
