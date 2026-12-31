import { useApp } from "./store";

/** `Plater::PopupObjectTableBySelection` / `PopupObjectTable`: opens the modal Object/Part Settings table. */
export function openObjectTable(object?: number, volume?: number) {
  useApp.setState({ objectTable: { object, volume } });
}

export function closeObjectTable() {
  useApp.setState({ objectTable: null });
}
