const target = new EventTarget();

/** `ObjectList` double click: frame the current selection (`GLCanvas3D::zoom_to_selection`). */
export function requestZoomToSelection() {
  target.dispatchEvent(new Event("zoom-selection"));
}

export function onZoomToSelection(listener: () => void) {
  target.addEventListener("zoom-selection", listener);
  return () => target.removeEventListener("zoom-selection", listener);
}
