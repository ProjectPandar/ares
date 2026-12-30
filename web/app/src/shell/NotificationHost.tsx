import { useSyncExternalStore } from "react";
import { notifications } from "../notifications/center";
import { useLegacyNotifications } from "../notifications/legacy";
import { useLiveValidationNotices } from "../notifications/liveValidation";

/** Renders the one notification stack; sources synchronize their notices into the host. */
export function NotificationHost() {
  useLegacyNotifications();
  useLiveValidationNotices();
  const notices = useSyncExternalStore(notifications.subscribe, notifications.getSnapshot, notifications.getSnapshot);
  return (
    <div className="notifications">
      {notices.map((notice) => (
        <div
          key={notice.id}
          className={`notification ${notice.level}`}
          role={notice.role}
          {...notice.attrs}
          data-testid={notice.testId}
        >
          <div className="notification-body">
            <p>{notice.text}</p>
            {notice.link && (
              <button type="button" className="notification-link" onClick={() => notice.link?.onClick()}>
                {notice.link.label}
              </button>
            )}
          </div>
          {notice.closable && (
            <button
              type="button"
              className="notification-close"
              aria-label="Close"
              onClick={() => notifications.dismiss(notice.id)}
            >
              {"✕"}
            </button>
          )}
        </div>
      ))}
    </div>
  );
}
