import type { PlaterSession, SliceOutput } from "./wasm/ares_wasm.js";
import type { SliceHandOver } from "./sliceHandover.js";
import { handoverTransfer } from "./sliceHandover.js";
import { keepPlateViewer, processedResult, replaceViewer } from "./workerViewer.js";

/** Takes the hand-over of `plate` out of `session` and transfers its buffers. */
export function takeSliceHandOverResult(session: PlaterSession, plate: number): [SliceHandOver, Transferable[]] {
  const handover = session.takeSliceHandOver(plate) as SliceHandOver;
  return [handover, handoverTransfer(handover)];
}

/** The helper's ordinary slice answer and the plate's hand-over, both as transferables. */
export function sliceHandOverResult(
  sessionId: number,
  plate: number,
  output: SliceOutput,
  session: PlaterSession,
): [unknown, Transferable[]] {
  const [answer, answerTransfer] = processedResult(output);
  const [handover, handoverTransferList] = takeSliceHandOverResult(session, plate);
  return [{ answer, handover }, [...answerTransfer, ...handoverTransferList]];
}

/** Accepts a helper hand-over in the main engine and keeps its preview for the plate. */
export function acceptSliceHandOverResult(
  sessionId: number,
  plate: number,
  handover: SliceHandOver,
  session: PlaterSession,
): [unknown, Transferable[]] {
  const vertices = session.acceptSliceHandOver(plate, handover);
  replaceViewer(vertices);
  keepPlateViewer(sessionId, plate);
  return [undefined, []];
}
