import { useEffect, useState } from "react";
import { cancelSlicing } from "../state/slicePlates";
import { setPreference } from "../state/preferenceActions";
import { useApp } from "../state/store";
import { DailyTip } from "./DailyTipsWindow";

/** `SlicingProgressNotification::get_duration` of a complete slice. */
const COMPLETE_MS = 3_000;
const ICONS = import.meta.glob<string>("../assets/orca/notification_*.svg", {
  eager: true,
  query: "?url&no-inline",
  import: "default",
});
const icon = (name: string) => ICONS[`../assets/orca/${name}.svg`];
const CancelIcon = () => (
  <span className="slicing-panel-icon">
    <img src={icon("notification_cancel")} alt="" className="default" />
    <img src={icon("notification_cancel_hover")} alt="" className="hover" />
  </span>
);
const CloseIcon = () => (
  <span className="slicing-panel-icon">
    <img src={icon("notification_close")} alt="" className="default light" />
    <img src={icon("notification_close_hover")} alt="" className="hover light" />
    <img src={icon("notification_close_dark")} alt="" className="default dark" />
    <img src={icon("notification_close_hover_dark")} alt="" className="hover dark" />
  </span>
);

/** `NotificationManager::SlicingProgressNotification`: the running slice's status, bar and percentage, then "Slice complete". */
export function SlicingProgressPanel() {
  const status = useApp((state) => state.slice.status);
  const canceled = useApp((state) => state.slice.status === "idle" && state.slice.canceled === true);
  const progress = useApp((state) => (state.slice.status === "slicing" ? state.slice.progress : undefined));
  const plate = useApp((state) => state.currentPlate);
  const showHints = useApp((state) => state.preferences.showHints);
  const [followed, setFollowed] = useState(false);
  const slicing = status === "slicing";
  // Adjusted while rendering: the panel follows a slice from its start to three seconds after its end.
  if (slicing && !followed) setFollowed(true);
  if (followed && !slicing && status !== "done" && !canceled) setFollowed(false);
  const ended = followed && (status === "done" || canceled);
  useEffect(() => {
    if (!ended) return;
    const timer = setTimeout(() => setFollowed(false), COMPLETE_MS);
    return () => clearTimeout(timer);
  }, [ended]);
  if (!slicing && !ended) return null;
  const percent = Math.round(progress?.percent ?? 0);
  return (
    <section className="notification slicing-panel" aria-label="Slicing progress">
      {ended ? (
        <div className="slicing-panel-status slicing-panel-end">
          <p className="slicing-panel-complete">{canceled ? "Slicing Canceled" : "Slice complete"}</p>
          <button type="button" className="slicing-panel-button" aria-label="Close" onClick={() => setFollowed(false)}>
            <CloseIcon />
          </button>
        </div>
      ) : (
        <div className="slicing-panel-status">
          <p>{progress ? `Slicing plate ${plate + 1}: ${progress.text}.` : `Slicing plate ${plate + 1}`}</p>
          <span>{percent}%</span>
          <button type="button" className="slicing-panel-button" aria-label="Cancel" onClick={() => cancelSlicing()}>
            <CancelIcon />
          </button>
          <progress max={100} value={percent} aria-label="Slicing" />
        </div>
      )}
      {showHints && <DailyTip />}
      <button
        type="button"
        className="slicing-panel-tips"
        aria-expanded={showHints}
        onClick={() => setPreference({ showHints: !showHints })}
      >
        {showHints ? "Collapse" : "Daily Tips"}
      </button>
    </section>
  );
}
