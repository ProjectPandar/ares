import type { PaintToolChannel } from "@ares-slicer/wasm";
import { useEffect, useRef } from "react";
import { showToolError } from "../state/toolError";
import { useApp } from "../state/store";
import { enterGizmo, leaveGizmo } from "../state/undoRedo";

/** Opens a painting tool's live selector; a failed open closes the tool and shows the error notice. */
export function usePaintTool(object: number, channel: PaintToolChannel, onClose: () => void, slot?: number) {
  const closeRef = useRef(onClose);
  useEffect(() => {
    closeRef.current = onClose;
  });
  useEffect(() => {
    if (object < 0 || channel.length === 0) return;
    enterGizmo();
    return () => void leaveGizmo();
  }, [object, channel]);
  useEffect(() => {
    let cancelled = false;
    let failed = false;
    void useApp
      .getState()
      .plater?.beginPaintTool(object, channel, slot)
      .catch((error) => {
        if (cancelled) return;
        failed = true;
        closeRef.current();
        showToolError(error);
      });
    return () => {
      cancelled = true;
      void useApp
        .getState()
        .plater?.closePaintTool(object, channel, slot)
        .catch((error) => {
          if (!failed) showToolError(error);
        });
    };
  }, [object, channel, slot]);
}
