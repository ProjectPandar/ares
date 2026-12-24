import type { SlicingWarning, WarningTarget } from "@ares-slicer/wasm";
import { useRouter } from "@tanstack/react-router";
import { useState } from "react";
import { useApp } from "../state/store";
import { jumpToWarning, warningLinkText } from "../state/warningLinks";

type Notice = {
  key: string;
  kind: "validation" | "slicing" | "error";
  level: "warning" | "serious" | "error";
  messageType?: string;
  text: string;
  target?: WarningTarget;
};

type Result = Extract<ReturnType<typeof useApp.getState>["slice"], { status: "done" | "error" }>;

function buildNotices(slice: Result): Notice[] {
  const validation: Notice[] = [];
  const seenValidation = new Set<string>();
  const slicing = new Map<string, { level: "warning" | "serious"; messages: string[]; target?: WarningTarget }>();
  const warnings: SlicingWarning[] = slice.warnings;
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
        ...(warning.target === undefined ? {} : { target: warning.target }),
      });
      continue;
    }
    const group = slicing.get(warning.messageType);
    if (group) group.messages.push(warning.message);
    else
      slicing.set(warning.messageType, {
        level: warning.messageType === "emptyGcodeLayers" ? "serious" : "warning",
        messages: [warning.message],
        ...(warning.target === undefined ? {} : { target: warning.target }),
      });
  }
  const notices: Notice[] = [];
  if (slice.status === "error") {
    notices.push({
      key: `error:${slice.error}`,
      kind: "error",
      level: "error",
      text: `Error:\n${slice.error}`,
      ...(slice.target === undefined ? {} : { target: slice.target }),
    });
  }
  notices.push(...validation);
  for (const [messageType, group] of slicing) {
    notices.push({
      key: `slicing:${messageType}`,
      kind: "slicing",
      level: group.level,
      messageType,
      text: `Warning:\n${group.messages.join("\n")}`,
      ...(group.target === undefined ? {} : { target: group.target }),
    });
  }
  return notices;
}

export function SliceWarnings() {
  const router = useRouter();
  const slice = useApp((state) =>
    state.slice.status === "done" || state.slice.status === "error" ? state.slice : undefined,
  );
  const [dismissed, setDismissed] = useState<{ slice: unknown; keys: Set<string> }>({
    slice: undefined,
    keys: new Set(),
  });
  if (!slice || (slice.status === "done" && !slice.warnings.length)) return null;
  const hidden = dismissed.slice === slice ? dismissed.keys : new Set<string>();
  const visible = buildNotices(slice).filter((notice) => !hidden.has(notice.key));
  if (!visible.length) return null;
  return (
    <div className="slice-warnings" data-testid="slice-warnings">
      {visible.map((notice) => {
        const link = notice.target ? warningLinkText(notice.target) : null;
        return (
          <div
            key={notice.key}
            className={`notification ${notice.level}`}
            role="status"
            data-testid="slice-warning"
            data-kind={notice.kind}
            data-level={notice.level}
            data-message-type={notice.messageType}
          >
            <div className="notification-body">
              <p>{notice.text}</p>
              {link && notice.target && (
                <button
                  type="button"
                  className="notification-link"
                  onClick={() => {
                    jumpToWarning(notice.target!, notice.kind !== "validation");
                    void router.navigate({ to: "/prepare" });
                  }}
                >
                  {link}
                </button>
              )}
            </div>
            <button
              className="notification-close"
              aria-label="Close"
              onClick={() => setDismissed({ slice, keys: new Set([...hidden, notice.key]) })}
            >
              {"✕"}
            </button>
          </div>
        );
      })}
    </div>
  );
}
