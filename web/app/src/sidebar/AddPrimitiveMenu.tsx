import type { MenuRow } from "../shell/MenuRows";
import { addPrimitive, PRIMITIVE_SHAPES } from "../state/primitiveSize";

/** `MenuFactory::append_submenu_add_generic` (`GUI_Factories.cpp:610-638`) primitive rows. */
export function addPrimitiveRows(): MenuRow[] {
  return PRIMITIVE_SHAPES.map((shape) => ({ label: shape, run: () => void addPrimitive(shape) }));
}
