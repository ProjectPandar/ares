import type { SlicingWarning } from "@ares-slicer/wasm";
import { useState } from "react";
import { useApp } from "../state/store";

type Notice = {
  key: string;
  kind: "validation" | "slicing";
  level: "warning" | "serious";
  messageType?: string;
  text: string;
};

function buildNotices(warnings: SlicingWarning[]): Notice[] {
  const validation: Notice[] = [];
  const seenValidation = new Set<string>();
  const slicing = new Map<string, { level: "warning" | "serious"; messages: string[] }>();
  for (const warning of warnings) {
    if (warning.kind === "validation") {
      const normalized = warning.message.replace(/\s+/g, "");
      if (seenValidation.has(normalized)) continue;
      seenValidation.add(normalized);
      validation.push({
        key: `validation:${normalized}`,
        kind: "validation",
        level: "warning",
        text: `WARNING:\n${warning.message}`,
      });
      continue;
    }
    const group = slicing.get(warning.messageType);
    if (group) group.messages.push(warning.message);
    else
      slicing.set(warning.messageType, {
        level: warning.messageType === "emptyGcodeLayers" ? "serious" : "warning",
        messages: [warning.message],
      });
  }
  const notices = [...validation];
  for (const [messageType, group] of slicing) {
    notices.push({
      key: `slicing:${messageType}`,
      kind: "slicing",
      level: group.level,
      messageType,
      text: `Warning:\n${group.messages.join("\n")}`,
    });
  }
  return notices;
}

export function SliceWarnings() {
  const slice = useApp((state) => (state.slice.status === "done" ? state.slice : undefined));
  const [dismissed, setDismissed] = useState<{ slice: unknown; keys: Set<string> }>({
    slice: undefined,
    keys: new Set(),
  });
  if (!slice?.warnings.length) return null;
  const hidden = dismissed.slice === slice ? dismissed.keys : new Set<string>();
  const visible = buildNotices(slice.warnings).filter((notice) => !hidden.has(notice.key));
  if (!visible.length) return null;
  return (
    <div className="slice-warnings" data-testid="slice-warnings">
      {visible.map((notice) => (
        <div
          key={notice.key}
          className={`notification ${notice.level}`}
          role="status"
          data-testid="slice-warning"
          data-kind={notice.kind}
          data-level={notice.level}
          data-message-type={notice.messageType}
        >
          <p>{notice.text}</p>
          <button
            className="notification-close"
            aria-label="Close"
            onClick={() => setDismissed({ slice, keys: new Set([...hidden, notice.key]) })}
          >
            {"✕"}
          </button>
        </div>
      ))}
    </div>
  );
}
