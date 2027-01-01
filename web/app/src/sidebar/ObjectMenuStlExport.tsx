import type { FilamentSelection } from "../state/filamentAssignment";
import { exportDrc, exportStl, stlSelectionKind } from "../state/exports";
import { useApp } from "../state/store";

/** Window `Plater::export_stl` selection rows; enabled only for full objects (`GUI_Factories.cpp:1075-1115`). */
export function ObjectMenuStlExport({
  targets,
  busy,
  onClose,
  multiple = false,
}: {
  targets: FilamentSelection[];
  busy: boolean;
  onClose: () => void;
  multiple?: boolean;
}) {
  const scene = useApp((state) => state.scene);
  const kind = stlSelectionKind(scene, targets);
  if (!multiple) {
    return (
      <>
        <button
          type="button"
          role="menuitem"
          title="Export as one STL"
          disabled={busy || kind !== "single"}
          onClick={() => {
            onClose();
            void exportStl(targets, false);
          }}
        >
          Export as one STL...
        </button>
        <button
          type="button"
          role="menuitem"
          title="Export as one DRC"
          disabled={busy || kind !== "single"}
          onClick={() => {
            onClose();
            void exportDrc(targets, false);
          }}
        >
          Export as one DRC...
        </button>
      </>
    );
  }
  if (targets.length < 2 || targets.some((item) => item.volume !== undefined)) return null;
  return (
    <>
      <button
        type="button"
        role="menuitem"
        title="Export as one STL"
        disabled={busy || kind !== "multiple"}
        onClick={() => {
          onClose();
          void exportStl(targets, false);
        }}
      >
        Export as one STL...
      </button>
      <button
        type="button"
        role="menuitem"
        title="Export as STLs"
        disabled={busy || kind !== "multiple"}
        onClick={() => {
          onClose();
          void exportStl(targets, true);
        }}
      >
        Export as STLs...
      </button>
      <button
        type="button"
        role="menuitem"
        title="Export as one DRC"
        disabled={busy || kind !== "multiple"}
        onClick={() => {
          onClose();
          void exportDrc(targets, false);
        }}
      >
        Export as one DRC...
      </button>
      <button
        type="button"
        role="menuitem"
        title="Export as DRCs"
        disabled={busy || kind !== "multiple"}
        onClick={() => {
          onClose();
          void exportDrc(targets, true);
        }}
      >
        Export as DRCs...
      </button>
    </>
  );
}
