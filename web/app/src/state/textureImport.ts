import type { TextureImportInfo, TextureImportPainted, TexturedMatchState } from "@ares-slicer/wasm";
import { useApp } from "./store";

export interface TextureImportSlot {
  preset: string;
  colour: string;
  isMixed: boolean;
}

export type TextureImportAnswer =
  | { kind: "confirmed"; painted: TextureImportPainted; state: TexturedMatchState }
  | { kind: "skipped" }
  | { kind: "cancelled" };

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

export function existingPhysicalHexes(slots: readonly TextureImportSlot[]) {
  return slots.filter((slot) => !slot.isMixed).map((slot) => slot.colour.toUpperCase());
}

export function shortHex(color: readonly [number, number, number]) {
  return `#${color
    .map((channel) => channel.toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase()}`;
}

/** Drops virtual filaments no longer referenced by a mapping row before Confirm. */
export function prepareTextureMatchState(state: TexturedMatchState): TexturedMatchState {
  const matches = state.matches.map((match) => ({ ...match }));
  const used = new Set<number>();
  for (const match of matches) {
    if (match.filamentIndex !== null && match.filamentIndex >= state.existingCount) used.add(match.filamentIndex);
  }
  const kept = [...used].sort((a, b) => a - b);
  const remap = new Map(kept.map((index, offset) => [index, state.existingCount + offset]));
  const colors = [...state.colors.slice(0, state.existingCount), ...kept.map((index) => state.colors[index])];
  const hexes = [...state.hexes.slice(0, state.existingCount), ...kept.map((index) => state.hexes[index])];
  for (const match of matches) {
    if (match.filamentIndex === null) continue;
    const mapped =
      match.filamentIndex >= state.existingCount ? (remap.get(match.filamentIndex) ?? null) : match.filamentIndex;
    match.filamentIndex = mapped;
    if (mapped !== null && colors[mapped]) match.filamentColor = colors[mapped];
  }
  return { ...state, colors, hexes, matches };
}

export function retargetMatch(
  state: TexturedMatchState,
  clusterIndex: number,
  filamentIndex: number,
): TexturedMatchState {
  return {
    ...state,
    matches: state.matches.map((match) =>
      match.clusterIndex === clusterIndex
        ? {
            ...match,
            filamentIndex,
            filamentColor: state.colors[filamentIndex] ?? match.filamentColor,
          }
        : match,
    ),
  };
}
