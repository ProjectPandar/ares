import { useEffect, useId, useRef } from "react";
import { useApp } from "../state/store";
import type { Viewport } from "./Viewport";
import { ConnectorPanel } from "./ConnectorPanel";
import { CutPanelBody } from "./CutPanelBody";
import { CutWarnings } from "./CutWarnings";
import { cutPanelDerived, performCut, useCutGrooveState, useCutPlaneEditing, useCutSidesState } from "./cutPanelState";
import "./cutPanel.css";

/** `GLGizmoCut3D`'s planar cut window (`GLGizmoCut.cpp:2906-3060`). */
export function CutPanel({
  object,
  instance,
  viewport,
  onClose,
}: {
  object: number;
  instance: number;
  viewport: Viewport | null;
  onClose: () => void;
}) {
  const titleId = useId();
  const ctx = useCutPlaneEditing(object, instance, onClose);
  const groove = useCutGrooveState(ctx.plane, viewport);
  const sides = useCutSidesState();
  const useInches = useApp((state) => state.useInches);
  const plater = useApp((state) => state.plater);
  const d = cutPanelDerived(ctx, groove, sides);
  const sectionToken = useRef(0);
  useEffect(() => {
    const token = ++sectionToken.current;
    if (!viewport || !plater || !ctx.plane || groove.grooveMode) {
      viewport?.section.setCaps(null);
      return;
    }
    const plane = ctx.plane;
    const normal: [number, number, number] = [plane.rotation[6], plane.rotation[7], plane.rotation[8]];
    const offset = normal[0] * plane.center[0] + normal[1] * plane.center[1] + normal[2] * plane.center[2];
    const center = [0, 1, 2].map((axis) => (plane.boundsMin[axis] + plane.boundsMax[axis]) / 2);
    const radius = Math.hypot(...[0, 1, 2].map((axis) => (plane.boundsMax[axis] - plane.boundsMin[axis]) / 2));
    const ratio =
      (normal[0] * center[0] + normal[1] * center[1] + normal[2] * center[2] + radius - offset) /
      (2 * Math.max(radius, 1e-6));
    let cancelled = false;
    void (async () => {
      const out = await plater.sectionCaps(normal, ratio, token);
      if (cancelled || token !== sectionToken.current) return;
      viewport.section.setCaps(out && out.length > 1 ? out.subarray(1) : null);
      viewport.render();
    })();
    return () => {
      cancelled = true;
      viewport.section.setCaps(null);
    };
  }, [viewport, plater, ctx.plane, groove.grooveMode]);
  useEffect(() => {
    if (!viewport) return;
    const plane = ctx.plane;
    if (!ctx.editingConnectors || !plane) {
      viewport.setCutConnectorClip(null);
      return;
    }
    const normal: [number, number, number] = [plane.rotation[6], plane.rotation[7], plane.rotation[8]];
    const offset = normal[0] * plane.center[0] + normal[1] * plane.center[1] + normal[2] * plane.center[2];
    viewport.setCutConnectorClip({ normal, offset });
    return () => viewport.setCutConnectorClip(null);
  }, [viewport, ctx.plane, ctx.editingConnectors]);
  useEffect(() => {
    if (!viewport) return;
    const plane = ctx.plane;
    if (!plane) {
      viewport.setCutColourPlane(null);
      return;
    }
    const normal: [number, number, number] = [plane.rotation[6], plane.rotation[7], plane.rotation[8]];
    const offset = normal[0] * plane.center[0] + normal[1] * plane.center[1] + normal[2] * plane.center[2];
    viewport.setCutColourPlane({ normal, offset });
    return () => viewport.setCutColourPlane(null);
  }, [viewport, ctx.plane]);
  return (
    <section className="popup cut-panel" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Cut</h1>
        </div>
      </header>
      <div className="dialog-body">
        {ctx.editingConnectors ? (
          <ConnectorPanel />
        ) : (
          <CutPanelBody
            plane={ctx.plane}
            useInches={useInches}
            positionEdit={ctx.positionEdit}
            setPositionEdit={ctx.setPositionEdit}
            busy={ctx.busy}
            edit={ctx.edit}
            setPlaneCenter={ctx.setPlaneCenter}
            resetPlaneDisabled={d.atInitial}
            onResetPlane={() => {
              ctx.setPositionEdit(null);
              void ctx.edit(ctx.resetPlane);
            }}
            groove={groove}
            sides={sides}
            keepUpper={d.keepUpper}
            keepLower={d.keepLower}
            hasConnectors={d.hasConnectors}
            selectionValid={d.selectionValid}
            selectionOneObject={d.selectionOneObject}
            keepAsParts={d.keepAsParts}
            connectorsDisabled={d.connectorsDisabled}
            resetDisabled={d.resetDisabled}
            canPerform={d.canPerform}
            sideDisabled={d.sideDisabled}
            onAddConnectors={() => void ctx.setEditingConnectors(true)}
            onReset={() => {
              ctx.setPositionEdit(null);
              void ctx.resetCut();
            }}
            onPerform={() => performCut(object, instance, onClose, ctx, groove, sides, d)}
            onClose={onClose}
          />
        )}
        <CutWarnings
          validation={ctx.cutValidation}
          keepAny={d.keepUpper || d.keepLower}
          grooveInvalid={
            groove.grooveMode &&
            ctx.cutValidation?.validContour !== false &&
            groove.metrics !== null &&
            !groove.metrics.valid
          }
        />
        {!ctx.editingConnectors && (ctx.error || ctx.planeError) && (
          <p className="cut-error" role="alert">
            {ctx.error ?? ctx.planeError}
          </p>
        )}
      </div>
    </section>
  );
}
