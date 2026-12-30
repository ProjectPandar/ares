import type { SlicingWarning, WarningTarget } from "@ares-slicer/wasm";
import { useRouter } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { openPlateGroupingDialog } from "../state/plateGrouping";
import { sliceCheckNotices } from "../state/sliceCheck";
import { useApp } from "../state/store";
import { jumpToWarning, warningLinkText } from "../state/warningLinks";
import { type NotificationInput, type NotificationLevel, notifications } from "./center";
import { useColumnNotices } from "./column";
import { useJobNotices } from "./jobs";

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

function useLoadNotices() {
  const warning = useApp((state) => state.loadWarning);
  const invalidValues = useApp((state) => state.invalidValues);
  useEffect(() => {
    const inputs: NotificationInput[] = [];
    if (warning)
      inputs.push({
        type: "load-warning",
        key: "load-warning",
        level: "warning",
        text: warning,
        role: "alert",
        testId: "load-warning",
        closable: true,
        onClose: () => useApp.setState({ loadWarning: undefined }),
      });
    if (invalidValues)
      inputs.push({
        type: "invalid-values",
        key: "invalid-values",
        level: "error",
        text: invalidValues,
        role: "alert",
        testId: "load-warning",
        closable: true,
        attrs: { "data-level": "error" },
        onClose: () => useApp.setState({ invalidValues: undefined }),
      });
    notifications.syncSource("load-warning", inputs);
  }, [warning, invalidValues]);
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

      if (slice.status === "done" && slice.pathConflict && !hidden.has("conflict")) {
        const conflict = slice.pathConflict;
        const [first, second] = conflict.objectNames;
        const targetName = second || first;
        const targetObject = conflict.objectIds[1] ?? conflict.objectIds[0];
        const targetInstance = conflict.instanceIds[1] ?? conflict.instanceIds[0];
        const target =
          targetObject === null || targetObject === undefined
            ? undefined
            : {
                objectId: targetObject,
                objectName: targetName,
                ...(targetInstance === null || targetInstance === undefined ? {} : { instanceId: targetInstance }),
              };
        inputs.push({
          type: "slice-conflict",
          key: "conflict",
          level: "serious",
          text: `Serious warning:\nConflicts of G-code paths have been found at layer ${conflict.layer}, Z = ${conflict.bottomZMm.toFixed(2)}mm. Please separate the conflicted objects farther (${first} <-> ${second}).`,
          role: "status",
          testId: "slice-warning",
          closable: true,
          attrs: { "data-kind": "path-conflict", "data-level": "serious" },
          link: target
            ? {
                label: `Jump to [${targetName}]`,
                onClick: () => {
                  jumpToWarning(target, false);
                  void router.navigate({ to: "/prepare" });
                },
              }
            : undefined,
          onClose: () => setDismissed({ slice, keys: new Set([...hidden, "conflict"]) }),
        });
      }

      if (slice.status === "done") {
        for (const notice of sliceCheckNotices(slice.gcodeCheckResult, isBblVendor)) {
          const key = `check:${notice.kind}`;
          if (hidden.has(key)) continue;
          inputs.push({
            type: `slice-check-${notice.kind}`,
            key,
            level: "error",
            text: notice.text,
            role: "alert",
            testId: "slice-check-notice",
            closable: true,
            attrs: { "data-kind": `check-${notice.kind}`, "data-level": "error" },
            link:
              notice.link === "wiki"
                ? {
                    label: "Click for more.",
                    onClick: () =>
                      window.open(
                        "https://wiki.bambulab.com/en/general/filament-guide-material-table",
                        "_blank",
                        "noopener,noreferrer",
                      ),
                  }
                : notice.link === "regroup"
                  ? {
                      label: "Click here to regroup",
                      onClick: () => {
                        void openPlateGroupingDialog(useApp.getState().currentPlate).catch((error: unknown) => {
                          const message = error instanceof Error ? error.message : String(error);
                          notifications.publish({
                            type: "dialog-error",
                            level: "error",
                            text: `Error:\n${message}`,
                            role: "alert",
                            testId: "slice-warning",
                            closable: true,
                            attrs: { "data-kind": "error", "data-level": "error" },
                          });
                        });
                      },
                    }
                  : undefined,
            onClose: () => setDismissed({ slice, keys: new Set([...hidden, key]) }),
          });
        }
      }
    }
    notifications.syncSource("slice-notices", inputs);
  }, [slice, isBblVendor, router, dismissed]);
}

export function useNotificationSources() {
  useLoadNotices();
  useTowerNotices();
  useSliceNotices();
  useColumnNotices();
  useJobNotices();
}
