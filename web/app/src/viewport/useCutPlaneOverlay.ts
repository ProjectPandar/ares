import { useEffect } from "react";
import { useCutPlane } from "../state/cutPlane";
import type { Viewport } from "./Viewport";

/** Keeps the cut-plane overlay in sync with the session's plane, connectors and selection. */
export function useCutPlaneOverlay(viewport: Viewport | null) {
  const state = useCutPlane(({ state: value }) => value);
  const connectors = useCutPlane(({ connectors: value }) => value);
  const selected = useCutPlane(({ selected: value }) => value);
  const editing = useCutPlane(({ editing: value }) => value);
  const validation = useCutPlane(({ validation: value }) => value);
  useEffect(() => {
    viewport?.cutPlane.set(state, connectors, selected, editing, validation);
  }, [viewport, state, connectors, selected, editing, validation]);
}
