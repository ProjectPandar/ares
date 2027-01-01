import { useEffect } from "react";
import { showToolError } from "../state/toolError";
import { useApp } from "../state/store";
import { enterGizmo, leaveGizmo } from "../state/undoRedo";

/** Opens a painting tool's live selector; a failed open closes the tool and shows the error notice. */
export function usePaintTool(
  object: number,
  channel: import("@ares-slicer/wasm").PaintToolChannel,
  onClose: () => void,
  slot?: number,
) {
  const gizmoKey = `${object}:${channel}`;
  useEffect(() => {
    if (!gizmoKey) return;
    enterGizmo();
    return () => {
      void leaveGizmo();
    };
  }, [gizmoKey]);
  useEffect(() => {
    let cancelled = false;
    let failed = false;
    void useApp
      .getState()
      .plater?.beginPaintTool(object, channel, slot)
      .catch((error) => {
        if (cancelled) return;
        failed = true;
        onClose();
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
  }, [object, channel, onClose, slot]);
}
