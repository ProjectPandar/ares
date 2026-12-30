import { type ReactNode, useSyncExternalStore } from "react";
import { notifications } from "../notifications/center";
import { useNotificationSources } from "../notifications/sources";
import { useLiveValidationNotices } from "../notifications/liveValidation";

/** Renders the one notification stack; sources synchronize their notices into the host. */
export function NotificationHost({ children }: { children?: ReactNode }) {
  useNotificationSources();
  useLiveValidationNotices();
  const notices = useSyncExternalStore(notifications.subscribe, notifications.getSnapshot, notifications.getSnapshot);
  return (
    <div className="notifications">
      {children}
      {notices.map((notice) => (
        <div
          key={notice.id}
          onPointerEnter={() => notifications.pauseFade(notice.id)}
          onPointerLeave={() => notifications.resumeFade(notice.id)}
          className={`notification ${notice.level}`}
          role={notice.role}
          {...notice.attrs}
          data-level={notice.level}
          data-testid={notice.testId}
          hidden={notice.hidden}
        >
          <div className="notification-body">
            <p>{notice.text}</p>
            {notice.link && (
              <button
                type="button"
                className="notification-link"
                data-testid={notice.link.testId}
                onClick={() => notice.link?.onClick()}
              >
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
