import { useApp } from "../state/store";

/** Fix Model result and painting-removed notifications (`GUI_ObjectList.cpp:6555-6589`). */
export function FixModelNotices() {
  const notices = useApp((state) => state.fixModelNotices);
  if (!notices.length) return null;
  return (
    <>
      {notices.map((notice) => (
        <div
          key={notice.id}
          className={`notification ${notice.level}`}
          role={notice.level === "warning" ? "alert" : "status"}
          data-testid="fix-model-notice"
        >
          <p className="fix-model-message">{notice.text}</p>
          <button
            className="notification-close"
            aria-label="Close"
            onClick={() =>
              useApp.setState(({ fixModelNotices }) => ({
                fixModelNotices: fixModelNotices.filter((item) => item.id !== notice.id),
              }))
            }
          >
            {"✕"}
          </button>
        </div>
      ))}
    </>
  );
}
