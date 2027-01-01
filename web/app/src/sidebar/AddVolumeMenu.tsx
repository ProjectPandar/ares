import type { MenuRow } from "../shell/MenuRows";
import { addPart, addPartFiles, PRIMITIVE_SHAPES } from "../state/parts";

/** One Add ... submenu (`GUI_Factories.cpp:790-828`): rows only. */
export function addVolumeRows(objectId: number, instance: number, volumeType: string): MenuRow[] {
  const load = () => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".stl,.oltp,.obj,.amf,.drc";
    input.multiple = true;
    input.onchange = () => {
      const files = [...(input.files ?? [])];
      if (files.length) void addPartFiles(objectId, instance, volumeType as never, files);
    };
    input.click();
  };
  return [
    { label: "Load...", run: load },
    "-",
    ...PRIMITIVE_SHAPES.map((shape) => ({
      label: shape,
      run: () => void addPart(objectId, instance, shape, volumeType as never),
    })),
    "-",
    { label: "Add Text", reason: "Text tools are not available in this branch." },
    { label: "Add SVG", reason: "SVG tools are not available in this branch." },
  ];
}
