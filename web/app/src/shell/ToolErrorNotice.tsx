import { useApp } from "../state/store";

/** A failure reported by a tool worker call. */
export function ToolErrorNotice() {
  const error = useApp((state) => state.toolError);
  if (!error) return null;
  return (
    <div className="notification error" role="alert" data-testid="tool-error-notice">
      <p>{error}</p>
      <button
        className="notification-close"
        aria-label="Close"
        onClick={() => useApp.setState({ toolError: undefined })}
      >
        {"✕"}
      </button>
    </div>
  );
}
