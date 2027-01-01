const EVENT = "ares:zoom-selection";

/** `ObjectList` double click: frame the current selection (`GLCanvas3D::zoom_to_selection`). */
export function requestZoomToSelection() {
  window.dispatchEvent(new Event(EVENT));
}

export function onZoomToSelection(listener: () => void) {
  window.addEventListener(EVENT, listener);
  return () => window.removeEventListener(EVENT, listener);
}
