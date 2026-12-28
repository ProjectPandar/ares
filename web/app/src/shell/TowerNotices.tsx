import { useApp } from "../state/store";

/** Prime-tower relocation notices (`GLCanvas3D.cpp:3647-3661`). */
export function TowerNotices() {
  const notices = useApp((state) => state.wipeTowerNotices);
  if (!notices.length) return null;
  return (
    <>
      {notices.map((notice) => (
        <div
          key={notice.id}
          className={`notification ${notice.level}`}
          role={notice.level === "warning" ? "alert" : "status"}
          data-testid="wipe-tower-notice"
          data-level={notice.level}
          data-plate={notice.plate}
          data-overlaps-objects={notice.overlapsObjects}
        >
          <p>{notice.text}</p>
          <button
            className="notification-close"
            aria-label="Close"
            onClick={() =>
              useApp.setState(({ wipeTowerNotices }) => ({
                wipeTowerNotices: wipeTowerNotices.filter((item) => item.id !== notice.id),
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
