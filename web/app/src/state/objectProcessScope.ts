import { clearOptionJump } from "./warningLinks";
import { useApp } from "./store";

/** The process panel's Objects scope; null means the current file's default (off). */
export function setObjectProcessEditing(editing: boolean) {
  useApp.setState((state) => ({ objectProcessScope: { file: state.file, editing } }));
}

/** The Edit Process Settings row: the same state switch as the Process panel's Objects button. */
export function toggleObjectProcessSettings() {
  const { objectProcessScope, file } = useApp.getState();
  const editing = objectProcessScope?.file === file && objectProcessScope.editing;
  clearOptionJump();
  setObjectProcessEditing(!editing);
}
