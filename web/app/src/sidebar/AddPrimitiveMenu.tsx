import type { MenuRow } from "../shell/MenuRows";
import { chooseFiles } from "./filePicker";
import { addPrimitive, PRIMITIVE_SHAPES } from "../state/primitiveSize";
import { addSvgObject } from "../state/svgText";
import { requestSvgOpen } from "../state/svgController";
import { showToolError } from "../state/toolError";

/** `MenuFactory::append_submenu_add_generic` (`GUI_Factories.cpp:610-638`) primitive rows. */
export function addPrimitiveRows(): MenuRow[] {
  return [
    {
      label: "SVG",
      title: "Add an SVG file",
      run: () =>
        chooseFiles(".svg", false, ([file]) => {
          if (file)
            void addSvgObject(file)
              .then((target) => target && requestSvgOpen())
              .catch(showToolError);
        }),
    },
    ...PRIMITIVE_SHAPES.map((shape) => ({ label: shape, run: () => void addPrimitive(shape) })),
  ];
}
