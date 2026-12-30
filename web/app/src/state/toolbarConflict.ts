import { useApp } from "./store";

export const TOOLBAR_CONFLICT_TEXT = "Error: Please close all toolbar menus first";

/** `GLGizmosManager::check_gizmos_closed_except(Undefined)` notice; returns true when refused. */
export function refuseWhenGizmoOpen(): boolean {
  if (useApp.getState().activeGizmo === null) return false;
  useApp.setState({ toolbarConflictNotice: TOOLBAR_CONFLICT_TEXT, paintingRemovedNotice: null });
  return true;
}
