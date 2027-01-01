import { clearOptionJump } from "./warningLinks";
import { useApp } from "./store";

/** The process panel's Objects scope; null means the current file's default (off). */
export function setObjectProcessEditing(editing: boolean) {
  useApp.setState((state) => ({ objectProcessScope: { file: state.file, editing } }));
}

/** `ObjectList::switch_to_object_process`: the menu row only switches the Objects scope on. */
export function openObjectProcessSettings() {
  clearOptionJump();
  setObjectProcessEditing(true);
}

/** The Process panel's Objects button toggles the Objects scope. */
export function toggleObjectProcessSettings() {
  const { objectProcessScope, file } = useApp.getState();
  const editing = objectProcessScope?.file === file && objectProcessScope.editing;
  clearOptionJump();
  setObjectProcessEditing(!editing);
}
