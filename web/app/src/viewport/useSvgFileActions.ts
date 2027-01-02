import type { RefObject } from "react";
import type { SvgVolumeSettings } from "@ares-slicer/wasm";
import { download } from "../state/gcodeExport";
import { bakeSvgVolume, changeSvgFile, forgetSvgPath, saveSvgAs, svgFileName, type SvgTarget } from "../state/svgText";
import { messageOf } from "./embossEditorHelpers";

/** File menu actions of the SVG window (`GLGizmoSVG.cpp:1462-1666`). */
export function useSvgFileActions({
  targetRef,
  settingsRef,
  fileBytes,
  flush,
  loadStored,
  setError,
  onClose,
}: {
  targetRef: RefObject<SvgTarget | null>;
  settingsRef: RefObject<SvgVolumeSettings | null>;
  fileBytes: Uint8Array<ArrayBuffer>;
  flush: () => Promise<void>;
  loadStored: (active: SvgTarget, syncFile: boolean) => Promise<SvgVolumeSettings | null>;
  setError: (error: string | null) => void;
  onClose: () => void;
}) {
  const changeFile = async (file: File) => {
    if (!targetRef.current) return;
    try {
      await flush();
      if (!(await changeSvgFile(targetRef.current, file))) return;
      const stored = await loadStored(targetRef.current, true);
      if (stored) setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const forgetPath = async () => {
    if (!targetRef.current) return;
    try {
      await flush();
      await forgetSvgPath(targetRef.current);
      await loadStored(targetRef.current, false);
      setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const saveAs = async () => {
    const base = settingsRef.current;
    if (!base || !targetRef.current) return;
    const name = `${svgFileName(base.path, base.pathIn3mf)}.svg`;
    download(fileBytes, name, "image/svg+xml");
    try {
      await flush();
      await saveSvgAs(targetRef.current, name);
      await loadStored(targetRef.current, false);
      setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const bake = async () => {
    if (!targetRef.current) return;
    try {
      await flush();
      if (await bakeSvgVolume(targetRef.current)) onClose();
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  return { changeFile, forgetPath, saveAs, bake };
}
