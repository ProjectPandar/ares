import type { SceneObject } from "@ares-slicer/wasm";
import { OrcaIcon } from "../shell/icons";
import { cmdDown } from "../shell/keys";
import { chooseFilamentTarget, sameTarget, type FilamentSelection } from "../state/filamentAssignment";
import { useApp } from "../state/store";

/**
 * The "Layers" row and the height ranges with a filament (`ObjectList::add_layer_root_item`, `add_layer_item`,
 * GUI_ObjectList.cpp:3557-3574, :4874-4891; the names, ObjectDataViewModel.cpp:165-172).
 */
export function ObjectLayerRanges({ object: { id, layerRanges = [] } }: { object: SceneObject }) {
  const selection = useApp((state) => state.filamentSelection);
  const row = (layers: NonNullable<FilamentSelection["layers"]>, icon: string, name: string) => {
    const target = { object: id, layers };
    const selected = selection.some((item) => sameTarget(item, target));
    return (
      <div
        key={name}
        role="treeitem"
        aria-selected={selected}
        className={`object-row object-part${selected ? " selected" : ""}`}
        onClick={(event) => chooseFilamentTarget(target, cmdDown(event) ? "toggle" : "select")}
      >
        <OrcaIcon name={icon} />
        <span className="object-name">{name}</span>
      </div>
    );
  };
  if (layerRanges.length === 0) return null;
  return (
    <>
      {row("all", "height_range_modifier", "Layers")}
      {layerRanges
        .filter(({ filament }) => filament !== null)
        .map(({ limits: [min, max] }) =>
          row([min, max], "height_range_layer", `Range ${min.toFixed(2)}-${max.toFixed(2)} (mm)`),
        )}
    </>
  );
}
