import type {
  CutGrooveMetrics,
  CutFrame,
  CutPlaneCutLine,
  CutPlaneDragMove,
  CutPlaneDragRotate,
  CutPlaneRequest,
  CutPlaneResponse,
  CutConnector,
} from "./protocol.js";
import type { CutGroove } from "./publicExports.js";
import { PlaterObjectTableMethods } from "./platerObjectTable.js";

/** Cut-plane frame, grabbers, cut line and editable connectors of a plater session. */
export class PlaterCutPlaneMethods extends PlaterObjectTableMethods {
  cutPlaneOpen(object: number, instance: number): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "open", object, instance });
  }

  cutPlane(): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "state" });
  }

  cutPlaneSetCenter(center: [number, number, number]): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "setCenter", center });
  }

  cutPlaneSetRotation(degrees: [number, number, number]): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "setRotation", degrees });
  }

  cutPlaneReset(): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "reset" });
  }

  async cutPlaneGrooveMetrics(frame: CutFrame, groove: CutGroove): Promise<CutGrooveMetrics> {
    const response = await this.#cutPlane({ op: "grooveMetrics", frame, groove });
    return response.groove!;
  }

  async cutPlaneClose(): Promise<void> {
    await this.#cutPlane({ op: "close" });
  }

  cutPlaneTogglePart(origin: [number, number, number], direction: [number, number, number]): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "togglePart", origin, direction });
  }

  cutPlaneFlip(): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "flip" });
  }

  cutPlaneShift(delta: number): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "shift", delta });
  }

  cutPlaneDragMove(request: CutPlaneDragMove): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "dragMove", request });
  }

  cutPlaneDragRotate(request: CutPlaneDragRotate): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "dragRotate", request });
  }

  cutPlaneCutLine(request: CutPlaneCutLine): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "cutLine", request });
  }

  cutConnectorAddWith(position: [number, number, number], template: CutConnector): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "connectorAddWith", position, template });
  }

  cutConnectorsReplace(connectors: CutConnector[]): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "connectorsReplace", connectors });
  }

  cutConnectorMove(index: number, position: [number, number, number]): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "connectorMove", index, position });
  }

  cutConnectorRemove(index: number): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "connectorRemove", index });
  }

  cutConnectorClear(): Promise<CutPlaneResponse> {
    return this.#cutPlane({ op: "connectorClear" });
  }

  async #cutPlane(operation: CutPlaneRequest["operation"]): Promise<CutPlaneResponse> {
    const globalOverrides = await this.globalOverrides();
    return (await this.request({
      kind: "platerCutPlane",
      sessionId: this.sessionId,
      operation,
      ...(globalOverrides === undefined ? {} : { globalOverrides }),
    })) as CutPlaneResponse;
  }
}
