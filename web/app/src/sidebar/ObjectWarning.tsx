import type { SceneVolume } from "@ares-slicer/wasm";
import { fixModel } from "../state/fixModel";

/** `get_warning_icon_name` warning icon; clicking it runs `fix_through_cgal` (`GUI_ObjectList.cpp:1675-1683`). */
export function ObjectWarning({
  objectIndex,
  volumeIndex,
  health,
}: {
  objectIndex: number;
  volumeIndex?: number;
  health: Pick<SceneVolume, "warning" | "warningTooltip">;
}) {
  if (!health.warning) return null;
  return (
    <button
      type="button"
      className="object-warning"
      aria-label="Repair model object"
      title={health.warningTooltip}
      onClick={(event) => {
        event.stopPropagation();
        void (volumeIndex === undefined
          ? fixModel({ kind: "objects", objects: [objectIndex] })
          : fixModel({ kind: "volumes", object: objectIndex, volumes: [volumeIndex] }));
      }}
    />
  );
}
