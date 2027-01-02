/** The preview input and window slice snapshot of one plate, as transferred between engines. */
export interface SliceHandOver {
  vertices: Uint32Array<ArrayBuffer>;
  toolColors: Uint8Array<ArrayBuffer>;
  colorPrintColors: Uint8Array<ArrayBuffer>;
  spiralVaseMode: boolean;
  snapshot: Uint8Array<ArrayBuffer>;
}

export function handoverTransfer(handover: SliceHandOver): Transferable[] {
  return [
    handover.vertices.buffer,
    handover.toolColors.buffer,
    handover.colorPrintColors.buffer,
    handover.snapshot.buffer,
  ];
}
