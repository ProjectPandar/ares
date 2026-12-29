import { useApp } from "./store";

/** Shows any tool worker failure in the error notice, replacing the earlier one. */
export function showToolError(error: unknown) {
  useApp.setState({ toolError: error instanceof Error ? error.message : String(error) });
}
