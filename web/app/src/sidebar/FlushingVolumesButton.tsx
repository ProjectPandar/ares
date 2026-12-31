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
 * flush data differs from the defaults (is_flush_config_modified, Plater.cpp:6702-6709). A press during a slot edit
 * opens the dialog once the edit has committed.
 */
export function FlushingVolumesButton({ disabled, editing }: { disabled: boolean; editing: boolean }) {
  const plater = useApp((state) => state.plater);
  const slots = useApp((state) => state.scene?.filamentSlots);
  const selection = useApp((state) => state.presetSelection);
  const overrides = useApp((state) => state.overrides);
  const draft = useApp((state) => state.processDraft);
  // The last loaded data, with the inputs it was loaded for.
  const [loaded, setLoaded] = useState<{ inputs: unknown[]; data?: FlushingVolumes }>();
  const [pressed, setPressed] = useState(false);
  const [shown, setShown] = useState<FlushingVolumes>();
  useEffect(() => {
    let current = true;
    const inputs = { plater, presetSelection: selection, overrides, processDraft: draft };
    const loadedFor = [plater, slots, selection, overrides, draft];
    // The data follows the session's slot edits, which change the slots but not the session.
    (slots ? loadFlushingVolumes(inputs) : Promise.resolve(undefined)).then(
      (data) => current && setLoaded({ inputs: loadedFor, data }),
      () => current && setLoaded({ inputs: loadedFor }),
    );
    return () => {
      current = false;
    };
  }, [plater, slots, selection, overrides, draft]);
  const data = loaded?.data;
  // open_flushing_dialog builds a modal over the config at the press (WipeTowerDialog.cpp:273-278, 335-345): a press
  // opens on the data loaded for the current inputs, once a reload in flight lands, and the dialog keeps that data.
  const inputs = [plater, slots, selection, overrides, draft];
  const upToDate = loaded?.inputs.every((value, index) => value === inputs[index]);
  if (pressed && upToDate && !editing) {
    setPressed(false);
    setShown(data);
  }
  return (
    <>
      <button
        type="button"
        className={`flushing-volumes-button${data?.modified ? " warning" : ""}`}
        disabled={disabled || !data}
        onClick={() => setPressed(true)}
      >
        Flushing volumes
      </button>
      {shown && (
        <Suspense>
          <FlushingVolumesDialog data={shown} onClose={() => setShown(undefined)} />
        </Suspense>
      )}
    </>
  );
}
