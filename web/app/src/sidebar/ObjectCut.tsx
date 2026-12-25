import type { SceneObject } from "@ares-slicer/wasm";
import { invalidateCutInfo } from "../state/cutInfo";
import { useApp } from "../state/store";

/**
 * The volumes with a row of their own (`can_add_volumes_to_object`, GUI_ObjectList.cpp:4362-4379): a
 * cut object lists its connectors in one row instead (`:4408-4410`).
 */
export function partRows({ isCut, volumes }: SceneObject) {
  if (!isCut) return volumes.length > 1 ? volumes : [];
  const parts = volumes.filter((volume) => !volume.isCutConnector);
  return parts.length > 1 || parts.some(({ type }) => type !== "ModelPart") ? parts : [];
}

/** Whether the object has the "Cut connectors" row (GUI_ObjectList.cpp:4134-4142). */
export const hasConnectorsRow = ({ isCut, volumes }: SceneObject) =>
  isCut === true && volumes.length > 1 && volumes.some((volume) => volume.isCutConnector);

/** The "Cut connectors" item; deleting it asks what to do with the cut (`ObjectList::del_info_item`). */
export function CutConnectorsRow({ object }: { object: number }) {
  const slicing = useApp((state) => state.slice.status === "slicing");
  const ask = () => !slicing && useApp.setState({ cutPrompt: { object, part: "connector" } });
  return (
    <div
      role="treeitem"
      aria-selected={false}
      tabIndex={0}
      className="object-row object-part"
      onKeyDown={(event) => {
        if (event.key !== "Delete" && event.key !== "Backspace") return;
        // The object list's own Delete would remove the selected object.
        event.preventDefault();
        ask();
      }}
    >
      <span className="object-name">Cut connectors</span>
      <button className="plate-delete" aria-label="Delete cut connectors" disabled={slicing} onClick={ask}>
        ×
      </button>
    </div>
  );
}

/** `MenuFactory::append_menu_item_invalidate_cut_info` (GUI_Factories.cpp:1660-1682), for a cut object. */
export function InvalidateCutItem({ object, onClose }: { object: SceneObject; onClose: () => void }) {
  const slicing = useApp((state) => state.slice.status === "slicing");
  if (!object.isCut) return null;
  return (
    <button
      type="button"
      role="menuitem"
      disabled={slicing}
      onClick={() => {
        onClose();
        void invalidateCutInfo(object.id);
      }}
    >
      Invalidate cut info
    </button>
  );
}
