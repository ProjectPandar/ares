import type { TextureImportInfo } from "@ares-slicer/wasm";
import { useApp } from "./store";

export interface TextureImportSlot {
  preset: string;
  colour: string;
  isMixed: boolean;
}

export type TextureImportAnswer = { kind: "confirmed" } | { kind: "skipped" } | { kind: "cancelled" };

export interface TextureImportDialogState {
  id: number;
  filename: string;
  handleId: number;
  info: TextureImportInfo;
  slots: readonly TextureImportSlot[];
  resolve: (answer: TextureImportAnswer | null) => void;
}

let nextId = 0;

export function askTextureImportDialog(
  request: Omit<TextureImportDialogState, "id" | "resolve">,
): Promise<TextureImportAnswer | null> {
  return new Promise((resolve) => {
    useApp.setState({
      textureImportDialog: {
        ...request,
        id: ++nextId,
        resolve: (answer) => {
          useApp.setState({ textureImportDialog: null });
          resolve(answer);
        },
      },
    });
  });
}

export function shortHex(color: readonly [number, number, number]) {
  return `#${color
    .map((channel) => channel.toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase()}`;
}
