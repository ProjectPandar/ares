/** `Selection::m_mode` (`Selection.hpp:207-223`), the selection's Instance or Volume mode. */
export type SelectionMode = "instance" | "volume";

let mode: SelectionMode = "instance";

export function currentSelectionMode(): SelectionMode {
  return mode;
}

export function setSelectionMode(next: SelectionMode) {
  mode = next;
}
