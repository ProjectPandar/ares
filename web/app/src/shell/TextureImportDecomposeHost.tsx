import { useEffect, useState } from "react";
import type { DecomposeDialogState, DecomposeMode, TexturedMatchState } from "@ares-slicer/wasm";
import { slicer } from "../state/slicer";
import { TextureImportDecompose } from "./TextureImportDecompose";

export function TextureImportDecomposeHost({
  handleId,
  cluster,
  onApplied,
  onClose,
  onError,
}: {
  handleId: number;
  cluster: number;
  onApplied: (state: TexturedMatchState) => void;
  onClose: () => void;
  onError: (error: unknown) => void;
}) {
  const [data, setData] = useState<DecomposeDialogState | null>(null);
  const [preferred, setPreferred] = useState<string | null>(null);
  useEffect(() => {
    let active = true;
    const load = async () => {
      try {
        const next = await slicer.textureImport.decomposeDialog(handleId, cluster, preferred);
        if (active) setData(next);
      } catch (error) {
        if (active) onError(error);
      }
    };
    void load();
    return () => {
      active = false;
    };
  }, [handleId, cluster, preferred, onError]);
  if (!data) return null;
  const changeType = (type: string) => setPreferred(type);
  const confirm = (mode: DecomposeMode) => {
    const apply = async () => {
      try {
        const state = await slicer.textureImport.applyDecompose(handleId, cluster, mode, data.preferredType);
        onApplied(state);
        onClose();
      } catch (error) {
        onError(error);
      }
    };
    void apply();
  };
  return <TextureImportDecompose data={data} onPreferred={changeType} onCancel={onClose} onConfirm={confirm} />;
}
