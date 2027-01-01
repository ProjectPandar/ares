import { useApp } from "../state/store";
import { PopupMenu } from "../shell/PopupMenu";
import type { MenuRow } from "../shell/MenuRows";
import { addHandyModelRows } from "./AddHandyModelsMenu";
import { addModelsRow } from "./AddModelsItem";
import { addPrimitiveRows } from "./AddPrimitiveMenu";
import { addEmbossObjectFromMenu } from "../state/embossText";
import { requestEmbossOpen } from "../state/embossController";
import { showToolError } from "../state/toolError";

/** The platform's default menu on a right click on empty space (`MenuFactory::create_default_menu`, `GUI_Factories.cpp:1708-1727`). */
export function DefaultMenu({ position, onClose }: { position: [number, number]; onClose: () => void }) {
  const slicing = useApp((state) => state.slice.status === "slicing");
  const rows: MenuRow[] = [
    { label: "Add Primitive", submenu: addPrimitiveRows(), disabled: slicing },
    { label: "Add Handy models", submenu: addHandyModelRows(), disabled: slicing },
    { ...addModelsRow(), disabled: slicing },
    {
      label: "Text",
      title: "Add a text object",
      disabled: slicing,
      run: () =>
        void addEmbossObjectFromMenu()
          .then((target) => {
            if (target) requestEmbossOpen();
          })
          .catch(showToolError),
    },
  ];
  return <PopupMenu rows={rows} label="Default menu" position={position} onClose={onClose} />;
}
