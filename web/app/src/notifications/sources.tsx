import type { SlicingWarning, WarningTarget } from "@ares-slicer/wasm";
import { useRouter } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { sliceCheckMessages } from "../state/sliceCheck";
import { useApp } from "../state/store";
import { jumpToWarning, warningLinkText } from "../state/warningLinks";
import { type NotificationInput, type NotificationLevel, notifications } from "./center";

type SliceNotice = {
  key: string;
  kind: "validation" | "slicing" | "error";
  level: "warning" | "serious" | "error";
  messageType?: string;
  text: string;
  target?: WarningTarget;
};

type SliceResult = Extract<ReturnType<typeof useApp.getState>["slice"], { status: "done" | "error" }>;

function buildSliceNotices(slice: SliceResult): SliceNotice[] {
  const slicing = new Map<string, { level: "warning" | "serious"; messages: string[]; target?: WarningTarget }>();
  const warnings: SlicingWarning[] = slice.warnings;
  for (const warning of warnings) {
    if (warning.kind === "validation") continue;
    const group = slicing.get(warning.messageType);
    if (group) group.messages.push(warning.message);
    else
      slicing.set(warning.messageType, {
        level: warning.messageType === "emptyGcodeLayers" ? "serious" : "warning",
        messages: [warning.message],
        ...(warning.target === undefined ? {} : { target: warning.target }),
      });
  }
  const notices: SliceNotice[] = [];
  if (slice.status === "error" && !slice.validation) {
    notices.push({
      key: `error:${slice.error}`,
      kind: "error",
      level: "error",
      text: `Error:\n${slice.error}`,
      ...(slice.target === undefined ? {} : { target: slice.target }),
    });
  }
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

function useLoadWarning() {
  const warning = useApp((state) => state.loadWarning);
  useEffect(() => {
    notifications.syncSource(
      "load-warning",
      warning
        ? [
            {
              type: "load-warning",
              level: "warning",
              text: warning,
              role: "alert",
              testId: "load-warning",
              closable: true,
              onClose: () => useApp.setState({ loadWarning: undefined }),
            },
          ]
        : [],
    );
  }, [warning]);
}

function useTowerNotices() {
  const towerNotices = useApp((state) => state.wipeTowerNotices);
  useEffect(() => {
    notifications.syncSource(
      "tower-notices",
      towerNotices.map((notice) => ({
        type: "wipe-tower-notice",
        key: `tower-${notice.id}`,
        level: notice.level,
        text: notice.text,
        role: notice.level === "warning" ? "alert" : "status",
        testId: "wipe-tower-notice",
        closable: true,
        attrs: {
          "data-level": notice.level,
          "data-plate": String(notice.plate),
          "data-overlaps-objects": String(notice.overlapsObjects),
        },
        onClose: () =>
          useApp.setState(({ wipeTowerNotices }) => ({
            wipeTowerNotices: wipeTowerNotices.filter((item) => item.id !== notice.id),
          })),
      })),
    );
  }, [towerNotices]);
}

function useSliceNotices() {
  const router = useRouter();
  const slice = useApp((state) =>
    state.slice.status === "done" || state.slice.status === "error" ? state.slice : undefined,
  );
  const isBblVendor = useApp((state) => state.printerPanel?.bbl ?? false);
  const [dismissed, setDismissed] = useState<{ slice: unknown; keys: Set<string> }>({
    slice: undefined,
    keys: new Set(),
  });

  useEffect(() => {
    const hidden = dismissed.slice === slice ? dismissed.keys : new Set<string>();
    const inputs: NotificationInput[] = [];
    if (slice) {
      for (const notice of buildSliceNotices(slice)) {
        if (hidden.has(notice.key)) continue;
        const linkLabel = notice.target ? warningLinkText(notice.target) : null;
        const level: NotificationLevel = notice.level;
        inputs.push({
          type:
            notice.kind === "validation"
              ? "validate-warning"
              : notice.kind === "slicing"
                ? "slicing-warning"
                : "slice-error",
          key: notice.key,
          level,
          text: notice.text,
          role: "status",
          testId: "slice-warning",
          closable: true,
          attrs: {
            "data-kind": notice.kind,
            "data-level": notice.level,
            ...(notice.messageType === undefined ? {} : { "data-message-type": notice.messageType }),
          },
          link:
            notice.target && linkLabel
              ? {
                  label: linkLabel,
                  onClick: () => {
                    jumpToWarning(notice.target!, notice.kind !== "validation");
                    void router.navigate({ to: "/prepare" });
                  },
                }
              : undefined,
          onClose: () => setDismissed({ slice, keys: new Set([...hidden, notice.key]) }),
        });
      }

      if (slice.status === "done" && slice.primeTowerOutside && !hidden.has("prime-tower-outside")) {
        inputs.push({
          type: "slice-prime-tower-outside",
          key: "prime-tower-outside",
          level: "warning",
          text: "Warning:\nThe prime tower extends beyond the plate boundary.",
          role: "status",
          testId: "slice-warning",
          closable: true,
          attrs: { "data-kind": "prime-tower-outside", "data-level": "warning" },
          onClose: () => setDismissed({ slice, keys: new Set([...hidden, "prime-tower-outside"]) }),
        });
      }

      if (slice.status === "done" && slice.pathConflict) {
        const [first, second] = slice.pathConflict.objectNames;
        inputs.push({
          type: "slice-conflict",
          key: "conflict",
          level: "warning",
          text: `Path conflict between “${first}” and “${second}” at ${slice.pathConflict.bottomZMm.toFixed(3)} mm.`,
          role: "status",
          closable: false,
        });
      }

      if (slice.status === "done") {
        const messages = sliceCheckMessages(slice.gcodeCheckResult, isBblVendor);
        if (messages.length > 0) {
          inputs.push({
            type: "slice-check",
            key: "check",
            level: "error",
            text: messages.join("\n"),
            role: "alert",
            testId: "slice-check-notice",
            closable: false,
          });
        }
      }
    }
    notifications.syncSource("slice-notices", inputs);
  }, [slice, isBblVendor, router, dismissed]);
}

export function useNotificationSources() {
  useLoadWarning();
  useTowerNotices();
  useSliceNotices();
}
