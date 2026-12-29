import { useApp } from "./store";

/** Shows a tool worker's error in the error notice, replacing any earlier one. */
export function showToolError(error: unknown) {
  useApp.setState({ toolError: error instanceof Error ? error.message : String(error) });
}
