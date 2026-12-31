import { useApp } from "./store";

/** `can_export_model()` (`MainFrame.cpp:3104-3115`): a loaded plater with at least one object. */
export function canPublishModel() {
  const { plater, scene, slice } = useApp.getState();
  return !!plater && !!scene?.objects.length && slice.status !== "slicing";
}

export function openPublishDialog() {
  if (canPublishModel()) useApp.setState({ publishDialogOpen: true });
}

export function closePublishDialog() {
  useApp.setState({ publishDialogOpen: false });
}
