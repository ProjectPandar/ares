import { useEffect } from "react";
import { useApp } from "../state/store";
import { notifications } from "./center";

function effectivePrintSequence(state: ReturnType<typeof useApp.getState>): string | undefined {
  const value = state.presetSelection?.process
    ? (state.processDraft.print_sequence ??
      (state.processBaseValues?.process === state.presetSelection.process
        ? state.processBaseValues.values.print_sequence
        : undefined))
    : (state.overrides.print_sequence ?? state.scene?.settings?.process.print_sequence);
  return typeof value === "string" ? value : undefined;
}

function useSeqPrintNotice() {
  const sequence = useApp(effectivePrintSequence);
  useEffect(() => {
    notifications.syncSource(
      "seq-print-info",
      sequence?.toLowerCase() === "by object"
        ? [
            {
              type: "seq-print-info",
              key: "seq-print-info",
              level: "print-info",
              text: "Print By Object:\nWe suggest using auto-arrange to avoid collisions when printing.",
              role: "status",
              testId: "seq-print-info-notice",
              durationMs: 864_000_000,
              closable: true,
              attrs: { "data-level": "print-info" },
            },
          ]
        : [],
    );
  }, [sequence]);
}

function usePlateInfoNotice() {
  const notice = useApp((state) => state.plateInfoNotice);
  useEffect(() => {
    notifications.syncSource(
      "plate-info",
      notice
        ? [
            {
              type: "plate-info",
              key: "plate-info",
              level: "warning",
              text: notice,
              role: "alert",
              testId: "plate-info-notice",
              closable: true,
              attrs: { "data-level": "warning" },
              onClose: () => useApp.setState({ plateInfoNotice: undefined }),
            },
          ]
        : [],
    );
  }, [notice]);
}

function useExportFinishedNotice() {
  const notice = useApp((state) => state.exportFinishedNotice);
  useEffect(() => {
    notifications.syncSource(
      "export-finished",
      notice
        ? [
            {
              type: "export-finished",
              key: "export-finished",
              level: "regular",
              text: notice,
              role: "status",
              testId: "export-finished-notice",
              durationMs: 20_000,
              closable: true,
              attrs: { "data-level": "regular" },
              onClose: () => useApp.setState({ exportFinishedNotice: undefined }),
            },
          ]
        : [],
    );
  }, [notice]);
}

export function useJobNotices() {
  useSeqPrintNotice();
  usePlateInfoNotice();
  useExportFinishedNotice();
}
