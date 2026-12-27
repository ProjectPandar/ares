import type { ProjectSessionSliceResult } from "./projectSliceSession.js";
import type { WorkerRequest } from "./protocol.js";
import { ResidentProject } from "./wasm/ares_wasm.js";
import { processedResult } from "./workerViewer.js";

type ProjectSessionRequest = Extract<
  WorkerRequest,
  {
    kind: "projectSessionOpen" | "projectSessionReplace" | "projectSessionSlice" | "projectSessionClose";
  }
>;

const sessions = new Map<number, { project: ResidentProject; revision: string | null }>();

// Synchronous operations run in Worker message order, including admission and viewer publication.
export function handleProjectSession(request: ProjectSessionRequest): [unknown, Transferable[]] {
  const { sessionId } = request;
  if (request.kind === "projectSessionOpen") {
    const project = new ResidentProject(request.input, request.plate, request.catalogJson);
    sessions.get(sessionId)?.project.free();
    sessions.set(sessionId, { project, revision: null });
    return [undefined, []];
  }
  const session = sessions.get(sessionId);
  if (!session) throw new Error("Project slice session is closed");
  switch (request.kind) {
    case "projectSessionReplace": {
      const { plugin } = request;
      if (plugin) {
        session.revision = session.project.replaceGCodePlugin(plugin.wasm, plugin.declarationJson);
      } else {
        session.project.clearGCodePlugin();
        session.revision = null;
      }
      return [{ pluginRevision: session.revision }, []];
    }
    case "projectSessionSlice": {
      const pluginRevision = session.revision;
      const sliced = session.project.slice(request.overrides);
      const pristineExport = sliced.reusedExport ? "reused" : "built";
      const [output, transfer] = processedResult(sliced.intoOutput());
      return [{ output, pluginRevision, pristineExport } satisfies ProjectSessionSliceResult, transfer];
    }
    case "projectSessionClose":
      session.project.free();
      sessions.delete(sessionId);
      return [undefined, []];
  }
}
