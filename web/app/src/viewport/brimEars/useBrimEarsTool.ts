import { useEffect } from "react";
import { useApp } from "../../state/store";
import { showToolError } from "../../state/toolError";
import type { Viewport } from "../Viewport";
import {
  addBrimEar,
  beginBrimEarDrag,
  clearBrimEarSelection,
  closeBrimEars,
  deleteBrimEarAt,
  dragBrimEarTo,
  endBrimEarDrag,
  finishBrimEarRadiusStep,
  openBrimEars,
  refreshBrimEars,
  selectBrimEar,
  selectBrimEarRange,
  useBrimEars,
  wheelBrimEarRadius,
} from "./state";

/** Opens the Brim Ears cache on the selected instance and wires the canvas gestures to it. */
export function useBrimEarsTool(
  viewport: Viewport | null,
  active: boolean,
  selectedObject: number | null,
  selectedInstance: number | null,
  onReset: () => void,
) {
  const plater = useApp((state) => state.plater);
  const scene = useApp((state) => state.scene);
  const view = useBrimEars((state) => state.view);
  const index = scene?.objects.findIndex(({ id }) => id === selectedObject) ?? -1;
  const instance = selectedInstance ?? 0;

  useEffect(() => {
    if (!viewport) return;
    if (!active || !plater || index < 0) {
      viewport.brimEars.setHandlers(null);
      viewport.brimEars.setView(null);
      return;
    }
    let cancelled = false;
    const run = (work: Promise<unknown>) => void work.catch(showToolError);
    viewport.brimEars.setHandlers({
      add: (position) => run(addBrimEar(position)),
      select: (ear, modifier) => run(selectBrimEar(ear, modifier)),
      selectRange: (ears, deselect) => run(selectBrimEarRange(ears, deselect)),
      clearSelection: () => run(clearBrimEarSelection()),
      deleteAt: (ear) => run(deleteBrimEarAt(ear)),
      dragStart: (ear) => run(beginBrimEarDrag(ear)),
      dragTo: (position) => run(dragBrimEarTo(position)),
      dragEnd: () => run(endBrimEarDrag()),
      wheelRadius: (up) => run(wheelBrimEarRadius(up)),
      finishRadius: finishBrimEarRadiusStep,
    });
    void openBrimEars(index, instance)
      .then((opened) => {
        if (!cancelled && useApp.getState().plater === plater) viewport.brimEars.setView(opened);
      })
      .catch((error) => {
        if (cancelled) return;
        viewport.brimEars.setView(null);
        onReset();
        showToolError(error);
      });
    return () => {
      cancelled = true;
      viewport.brimEars.setHandlers(null);
      viewport.brimEars.setView(null);
      void closeBrimEars().catch(showToolError);
    };
  }, [viewport, active, plater, index, instance, onReset]);

  useEffect(() => {
    viewport?.brimEars.setView(active ? view : null);
  }, [viewport, active, view]);

  useEffect(() => {
    if (!active || !view) return;
    if (view.objectId !== selectedObject || view.instance !== instance) onReset();
  }, [active, view, selectedObject, instance, onReset]);

  // Undo/redo and other plater edits restore the session cache; the opened view mirrors it.
  useEffect(() => {
    if (!active || !viewport || !scene || !useBrimEars.getState().view) return;
    let cancelled = false;
    void refreshBrimEars().catch((error) => {
      if (!cancelled) showToolError(error);
    });
    viewport.brimEars.refresh();
    return () => {
      cancelled = true;
    };
  }, [viewport, active, scene]);
}
