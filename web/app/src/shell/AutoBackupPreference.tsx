import { useState } from "react";
import { intervalChanged } from "../state/autoBackup";
import { setPreference } from "../state/preferenceActions";
import { useApp } from "../state/store";

/** `Preferences.cpp:880-945`: Auto backup switch and interval in seconds. */
export function AutoBackupPreference() {
  const preferences = useApp((state) => state.preferences);
  const [text, setText] = useState(String(preferences.backupIntervalSeconds));
  const commit = (value = text) => {
    const digits = value.replace(/\D/g, "");
    const seconds = Math.min(2_147_483, Number(digits) || 0);
    setText(String(seconds));
    setPreference({ backupIntervalSeconds: seconds });
    intervalChanged();
  };
  return (
    <div className="field">
      <span>Auto backup</span>
      <div className="preferences-number">
        <input
          type="checkbox"
          aria-label="Auto backup"
          title="Backup your project periodically to help with restoring from an occasional crash."
          checked={preferences.autoBackup}
          onChange={(event) => {
            setPreference({ autoBackup: event.target.checked });
            intervalChanged();
          }}
        />
        <input
          type="text"
          inputMode="numeric"
          aria-label="Auto backup interval in seconds"
          title="The period of backup in seconds."
          disabled={!preferences.autoBackup}
          value={text}
          onChange={(event) => setText(event.target.value.replace(/\D/g, ""))}
          onBlur={() => commit()}
          onKeyDown={(event) => {
            if (event.key === "Enter") commit();
          }}
        />
        <span className="muted">sec</span>
      </div>
    </div>
  );
}
