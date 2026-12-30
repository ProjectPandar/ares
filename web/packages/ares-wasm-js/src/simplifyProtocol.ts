export type PlaterApplySimplifiedMeshRequest = {
  id: number;
  kind: "platerApplySimplifiedMesh";
  sessionId: number;
  object: number;
  volume: number;
  vertices: Float32Array;
  indices: Uint32Array;
  keepPainting: boolean;
};
