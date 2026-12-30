/** A drag rectangle in viewport client coordinates, as `GLSelectionRectangle` holds it. */
export type SelectionRectangle = {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  deselect: boolean;
};

const elements = new WeakMap<HTMLElement, SelectionRectangleElement>();

/** The dashed Orca selection rectangle shared by the canvas and the brim-ear tool. */
export class SelectionRectangleElement {
  readonly #container: HTMLElement;
  readonly #element: HTMLDivElement;
  #owner: object | null = null;

  constructor(container: HTMLElement) {
    this.#container = container;
    this.#element = document.createElement("div");
    this.#element.className = "selection-rectangle";
    this.#element.hidden = true;
    container.appendChild(this.#element);
  }

  set(rectangle: SelectionRectangle | null, owner: object) {
    if (!rectangle) {
      if (this.#owner !== owner) return;
      this.#owner = null;
      this.#element.hidden = true;
      return;
    }
    this.#owner = owner;
    const bounds = this.#container.getBoundingClientRect();
    this.#element.hidden = false;
    this.#element.style.left = `${Math.min(rectangle.x0, rectangle.x1) - bounds.left}px`;
    this.#element.style.top = `${Math.min(rectangle.y0, rectangle.y1) - bounds.top}px`;
    this.#element.style.width = `${Math.abs(rectangle.x1 - rectangle.x0)}px`;
    this.#element.style.height = `${Math.abs(rectangle.y1 - rectangle.y0)}px`;
  }

  remove() {
    this.#element.remove();
    elements.delete(this.#container);
  }
}

/** The one rectangle element of a viewport container, shared by the canvas and the brim-ear tool. */
export function selectionRectangleElement(container: HTMLElement) {
  let element = elements.get(container);
  if (!element) {
    element = new SelectionRectangleElement(container);
    elements.set(container, element);
  }
  return element;
}
