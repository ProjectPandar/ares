import type { MenuItem } from "../shell/MenuRows";
import { addModels } from "../state/loadFiles";

/** `MenuFactory::create_default_menu` Add Models (`GUI_Factories.cpp:1717-1719`). */
export function addModelsRow(): MenuItem {
  return {
    label: "Add Models",
    title: "Add model files to the current project",
    run: () => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = ".stl,.oltp,.obj,.amf,.drc,.3mf,.step,.stp,.scad,.zip";
      input.multiple = true;
      input.onchange = () => {
        const files = [...(input.files ?? [])];
        if (files.length) void addModels(files);
      };
      input.click();
    },
  };
}
