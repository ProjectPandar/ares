import type { MenuItem } from "../shell/MenuRows";
import { addModels } from "../state/loadFiles";
import { chooseFiles } from "./filePicker";

/** `MenuFactory::create_default_menu` Add Models (`GUI_Factories.cpp:1717-1719`). */
export function addModelsRow(): MenuItem {
  return {
    label: "Add Models",
    title: "Add model files to the current project",
    run: () =>
      chooseFiles(".stl,.oltp,.obj,.amf,.drc,.3mf,.step,.stp,.scad,.zip", true, (files) => void addModels(files)),
  };
}
