import { useApp } from "../state/store";

export function ExportNotice() {
  const notices = useApp((state) => state.exportNotices);
  if (!notices?.length) return null;
  return (
    <div className="notification warning" role="alert" data-testid="export-notice">
      {notices.map((notice) => (
        <p key={notice}>{notice}</p>
      ))}
      <button
        className="notification-close"
        aria-label="Close"
        onClick={() => useApp.setState({ exportNotices: undefined })}
      >
        {"✕"}
      </button>
    </div>
  );
}
