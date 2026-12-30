import { openSimplify, simplifyNoticeObjects } from "../state/simplify";
import { useApp } from "../state/store";

/** Big-mesh suggestion (`GLGizmoSimplify::add_simplify_suggestion_notification`) and painting notice. */
export function SimplifyNotices() {
  const scene = useApp((state) => state.scene);
  const dismissed = useApp((state) => state.dismissedSimplifyNotices);
  const message = useApp((state) => state.simplifyMessage);
  const notice = useApp((state) => state.simplifyNotice);
  const objects = simplifyNoticeObjects(scene).filter(({ id }) => !dismissed.includes(id));
  if (!objects.length && !message && !notice) return null;
  return (
    <>
      {message && (
        <div className="notification warning" role="alertdialog" aria-label="Error">
          <p>{message}</p>
          <button
            type="button"
            className="notification-close"
            aria-label="Close"
            onClick={() => useApp.setState({ simplifyMessage: null })}
          >
            {"✕"}
          </button>
        </div>
      )}
      {notice && (
        <div className="notification regular" role="status" data-testid="simplify-painting-notice">
          <p>{notice.text}</p>
          <button
            type="button"
            className="notification-close"
            aria-label="Close"
            onClick={() => useApp.setState({ simplifyNotice: null })}
          >
            {"✕"}
          </button>
        </div>
      )}
      {objects.map((object) => {
        const volume = object.volumes[0];
        return (
          <div key={object.id} className="notification regular" role="status" data-testid="simplify-notice">
            <p>
              {`Processing model '${object.name}' with more than 1M triangles could be slow. It is highly recommended to simplify the model.`}
            </p>
            <button type="button" className="notification-link" onClick={() => openSimplify(object.id, volume.id)}>
              Simplify model
            </button>
            <button
              type="button"
              className="notification-close"
              aria-label="Close"
              onClick={() =>
                useApp.setState((state) => ({
                  dismissedSimplifyNotices: [...new Set([...state.dismissedSimplifyNotices, object.id])],
                }))
              }
            >
              {"✕"}
            </button>
          </div>
        );
      })}
    </>
  );
}
