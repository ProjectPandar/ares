import { useEffect } from "react";
import { useApp } from "../../state/store";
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
    viewport.brimEars.setHandlers({
      add: (position) => void addBrimEar(position),
      select: (ear, modifier) => void selectBrimEar(ear, modifier),
      selectRange: (ears, deselect) => void selectBrimEarRange(ears, deselect),
      clearSelection: () => void clearBrimEarSelection(),
      deleteAt: (ear) => void deleteBrimEarAt(ear),
      dragStart: (ear) => void beginBrimEarDrag(ear),
      dragTo: (position) => void dragBrimEarTo(position),
      dragEnd: () => void endBrimEarDrag(),
      wheelRadius: (up) => void wheelBrimEarRadius(up),
      finishRadius: finishBrimEarRadiusStep,
    });
    void openBrimEars(index, instance)
      .then((opened) => {
        if (!cancelled && useApp.getState().plater === plater) viewport.brimEars.setView(opened);
      })
      .catch(() => {
        if (!cancelled) onReset();
      });
    return () => {
      cancelled = true;
      viewport.brimEars.setHandlers(null);
      viewport.brimEars.setView(null);
      void closeBrimEars().catch((error) => console.error("closing Brim Ears failed", error));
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
    void refreshBrimEars().catch(() => undefined);
    viewport.brimEars.refresh();
  }, [viewport, active, scene]);
}
