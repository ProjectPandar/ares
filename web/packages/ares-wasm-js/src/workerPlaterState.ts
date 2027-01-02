import type { PlaterSession } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import { sessionFor } from "./platerEdit.js";
import { activatePlateViewer, dropPlateViewer } from "./workerViewer.js";

type PlaterStateRequest = Extract<
  WorkerRequest,
  {
    kind:
      | "platerPreview"
      | "platerPlateFilamentGrouping"
      | "platerShowsFlushOptions"
      | "platerWouldSplitLeaveFloatingParts"
      | "platerCanDropObjects"
      | "platerCanDropParts"
      | "platerSetPlateFilamentGrouping"
      | "platerPlateFilamentSequences"
      | "platerSetPlateFilamentSequences"
      | "platerBoundingSphere"
      | "platerAbsoluteRotation"
      | "platerInstanceFrame"
      | "platerScaleAndSize";
  }
>;

export function handlePlaterState(
  request: PlaterStateRequest,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const session = (id: number) => sessionFor(id, sessions);
  switch (request.kind) {
    case "platerPreview":
      return [activatePlateViewer(request.sessionId, request.plate), []];
    case "platerPlateFilamentGrouping":
      return [JSON.parse(session(request.sessionId).plateFilamentGrouping(request.index)), []];
    case "platerShowsFlushOptions":
      return [session(request.sessionId).showsFlushOptions(request.object), []];
    case "platerWouldSplitLeaveFloatingParts":
      return [session(request.sessionId).wouldSplitLeaveFloatingParts(request.object), []];
    case "platerCanDropObjects":
      return [session(request.sessionId).canDropObjects(Uint32Array.from(request.selection.flat())), []];
    case "platerCanDropParts":
      return [session(request.sessionId).canDropParts(Uint32Array.from(request.parts.flat())), []];
    case "platerSetPlateFilamentGrouping": {
      const { sessionId, index, mode, maps } = request;
      const changed = session(sessionId).setPlateFilamentGrouping(index, mode, maps && Int32Array.from(maps));
      if (changed) dropPlateViewer(sessionId, index + 1);
      return [changed, []];
    }
    case "platerPlateFilamentSequences":
      return [JSON.parse(session(request.sessionId).plateFilamentSequences(request.index)), []];
    case "platerSetPlateFilamentSequences": {
      const { sessionId, index, sequences } = request;
      const changed = session(sessionId).setPlateFilamentSequences(index, sequences);
      if (changed) dropPlateViewer(sessionId, index + 1);
      return [changed, []];
    }
    case "platerBoundingSphere":
      return [[...session(request.sessionId).boundingSphere(request.object, request.instance)], []];
    case "platerAbsoluteRotation":
      return [[...session(request.sessionId).absoluteRotation(request.object, request.instance)], []];
    case "platerInstanceFrame":
      return [
        JSON.parse(session(request.sessionId).instanceFrame(request.object, request.instance, request.coordinates)),
        [],
      ];
    case "platerScaleAndSize": {
      const values = session(request.sessionId).scaleAndSize(request.object, request.instance, request.coordinates);
      return [{ scale: [...values.subarray(0, 3)], size: [...values.subarray(3)] }, []];
    }
  }
}
