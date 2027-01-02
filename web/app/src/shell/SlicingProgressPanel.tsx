import { useEffect, useState } from "react";
import { setPreference } from "../state/preferenceActions";
import { useApp } from "../state/store";
import { DailyTip } from "./DailyTipsWindow";

/** `SlicingProgressNotification::get_duration` of a complete slice. */
const COMPLETE_MS = 3_000;

/** `NotificationManager::SlicingProgressNotification`: the running slice's status, bar and percentage, then "Slice complete". */
export function SlicingProgressPanel() {
  const status = useApp((state) => state.slice.status);
  const progress = useApp((state) => (state.slice.status === "slicing" ? state.slice.progress : undefined));
  const plate = useApp((state) => state.currentPlate);
  const showHints = useApp((state) => state.preferences.showHints);
  const [followed, setFollowed] = useState(false);
  const slicing = status === "slicing";
  // Adjusted while rendering: the panel follows a slice from its start to three seconds after its end.
  if (slicing && !followed) setFollowed(true);
  if (followed && !slicing && status !== "done") setFollowed(false);
  const complete = followed && status === "done";
  useEffect(() => {
    if (!complete) return;
    const timer = setTimeout(() => setFollowed(false), COMPLETE_MS);
    return () => clearTimeout(timer);
  }, [complete]);
  if (!slicing && !complete) return null;
  const percent = Math.round(progress?.percent ?? 0);
  return (
    <section className="notification slicing-panel" aria-label="Slicing progress">
      {complete ? (
        <p className="slicing-panel-complete">Slice complete</p>
      ) : (
        <div className="slicing-panel-status">
          <p>{progress ? `Slicing plate ${plate + 1}: ${progress.text}.` : `Slicing plate ${plate + 1}`}</p>
          <span>{percent}%</span>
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
