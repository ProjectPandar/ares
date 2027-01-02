import type { PaintChannel } from "@ares-slicer/wasm";
import { useEffect, useRef } from "react";
import { showToolError } from "../state/toolError";
import { useApp } from "../state/store";
import { enterGizmo, leaveGizmo } from "../state/undoRedo";

/** Opens a painting tool's live selector; a failed open closes the tool and shows the error notice. */
export function usePaintTool(object: number, channel: PaintChannel, onClose: () => void) {
  const closeRef = useRef(onClose);
  useEffect(() => {
    closeRef.current = onClose;
  });
  useEffect(() => {
    let cancelled = false;
    let failed = false;
    enterGizmo();
    void useApp
      .getState()
      .plater?.beginPaintTool(object, channel)
      .catch((error) => {
        if (cancelled) return;
        failed = true;
        closeRef.current();
        showToolError(error);
      });
    return () => {
      cancelled = true;
      void leaveGizmo();
      void useApp
        .getState()
        .plater?.closePaintTool(object, channel)
        .catch((error) => {
          if (!failed) showToolError(error);
        });
    };
  }, [object, channel]);
}
