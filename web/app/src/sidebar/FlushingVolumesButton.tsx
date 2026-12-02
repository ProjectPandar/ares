import type { FlushingVolumes } from "@ares-slicer/wasm";
import { lazy, Suspense, useEffect, useState } from "react";
import { loadFlushingVolumes } from "../state/flushingVolumes";
import { useApp } from "../state/store";
import "./flushingVolumes.css";

const FlushingVolumesDialog = lazy(() =>
  import("./FlushingVolumesDialog").then((module) => ({ default: module.FlushingVolumesDialog })),
);

/**
 * The filament title's "Flushing volumes" button (Plater.cpp:3330-3343), which opens the dialog
 * (open_flushing_dialog, WipeTowerDialog.cpp:273-290). It has set_flushing_volume_warning's border while the stored
 * flush data differs from the defaults (is_flush_config_modified, Plater.cpp:6702-6709).
 */
export function FlushingVolumesButton({ disabled }: { disabled: boolean }) {
  const plater = useApp((state) => state.plater);
  const slots = useApp((state) => state.scene?.filamentSlots);
  const selection = useApp((state) => state.presetSelection);
  const overrides = useApp((state) => state.overrides);
  const draft = useApp((state) => state.processDraft);
  const [data, setData] = useState<FlushingVolumes>();
  const [open, setOpen] = useState(false);
  useEffect(() => {
    let current = true;
    const inputs = { plater, presetSelection: selection, overrides, processDraft: draft };
    // The data follows the session's slot edits, which change the slots but not the session.
    (slots ? loadFlushingVolumes(inputs) : Promise.resolve(undefined)).then(
      (loaded) => current && setData(loaded),
      () => current && setData(undefined),
    );
    return () => {
      current = false;
    };
  }, [plater, slots, selection, overrides, draft]);
  return (
    <>
      <button
        type="button"
        className={`flushing-volumes-button${data?.modified ? " warning" : ""}`}
        disabled={disabled || !data}
        onClick={() => setOpen(true)}
      >
        Flushing volumes
      </button>
      {open && data && (
        <Suspense>
          <FlushingVolumesDialog data={data} onClose={() => setOpen(false)} />
        </Suspense>
      )}
    </>
  );
}
