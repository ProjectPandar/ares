import type { PlaterSession } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";

export function handleMeasure(
  request: WorkerRequest,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] | null {
  const session = (id: number) => {
    const value = sessions.get(id);
    if (!value) throw new Error("Plater session is closed");
    return value;
  };
  switch (request.kind) {
    case "platerMeasureOpen":
      return [
        JSON.parse(
          session(request.sessionId).measureOpen(
            Uint32Array.from(request.selected),
            request.useInches,
            request.selectionMode,
            request.frame,
          ),
        ),
        [],
      ];
    case "platerMeasureSetSelection":
      return [
        JSON.parse(
          session(request.sessionId).measureSetSelection(Uint32Array.from(request.selected), request.selectionMode),
        ),
        [],
      ];
    case "platerMeasurePickCenter":
      return [JSON.parse(session(request.sessionId).measurePickCenter(request.slot)), []];
    case "platerMeasureClose":
      session(request.sessionId).measureClose();
      return [undefined, []];
    case "platerMeasureState":
      return [JSON.parse(session(request.sessionId).measureState()), []];
    case "platerMeasureSetInches":
      return [JSON.parse(session(request.sessionId).measureSetInches(request.useInches)), []];
    case "platerMeasurePick":
      return [
        JSON.parse(
          session(request.sessionId).measurePick(
            Uint32Array.from(request.target),
            request.face,
            Float64Array.from(request.point),
            request.pointSelection ?? false,
          ),
        ),
        [],
      ];
    case "platerMeasureHover":
      return [
        JSON.parse(
          session(request.sessionId).measureHover(
            Uint32Array.from(request.target),
            request.face,
            Float64Array.from(request.point),
          ),
        ),
        [],
      ];
    case "platerAssembleOpen":
      return [
        JSON.parse(
          session(request.sessionId).assembleOpen(
            Uint32Array.from(request.selected),
            request.useInches ?? false,
            request.selectionMode,
            request.frame,
          ),
        ),
        [],
      ];
    case "platerAssembleSetSelection":
      return [
        JSON.parse(
          session(request.sessionId).assembleSetSelection(Uint32Array.from(request.selected), request.selectionMode),
        ),
        [],
      ];
    case "platerAssembleSetMode":
      return [JSON.parse(session(request.sessionId).assembleSetMode(request.mode)), []];
    case "platerAssembleAction":
      return [JSON.parse(session(request.sessionId).assembleAction(request.action, request.value)), []];
    case "platerAssembleSetXyz":
      return [JSON.parse(session(request.sessionId).assembleSetXyz(request.axis, request.value)), []];
    case "platerMeasureReset":
      return [JSON.parse(session(request.sessionId).measureReset(request.which)), []];
    case "platerMeasureEscape":
      return [JSON.parse(session(request.sessionId).measureEscape()), []];
    default:
      return null;
  }
}
