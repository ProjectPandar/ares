import { useEffect, useId, useState } from "react";
import { useApp } from "../state/store";
import { cutFrame, useCutPlane } from "../state/cutPlane";
import type { Viewport } from "./Viewport";
import { ConnectorPanel } from "./ConnectorPanel";
import { CutPanelBody } from "./CutPanelBody";
import { CutWarnings } from "./CutWarnings";
import { cutPanelDerived, performCut, useCutGrooveState, useCutPlaneEditing, useCutSidesState } from "./cutPanelState";
import { nextSectionToken } from "./sectionToken";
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
  const [fromBelow, setFromBelow] = useState(false);
  const dragging = useCutPlane((state) => state.dragging);
  const halves = groove.grooveMode && groove.grooveValid && !groove.sliding && !dragging;
  const setCutError = ctx.setError;
  useEffect(() => {
    if (!halves) viewport?.setCutHalves([]);
  }, [viewport, halves]);
  useEffect(() => () => viewport?.setCutHalves([]), [viewport]);
  useEffect(() => {
    if (!viewport || !plater || !ctx.plane || !halves) return;
    let cancelled = false;
    plater.cutGroovePreview(cutFrame(ctx.plane), groove.groove, nextSectionToken()).then(
      (parts) => {
        if (!cancelled && parts) viewport.setCutHalves(parts);
      },
      (failure: Error) => {
        if (cancelled) return;
        viewport.setCutHalves([]);
        setCutError(failure.message);
      },
    );
    return () => {
      cancelled = true;
    };
  }, [viewport, plater, ctx.plane, groove.groove, halves, setCutError]);
  useEffect(() => {
    viewport?.setCutSideListener(setFromBelow);
    return () => viewport?.setCutSideListener(undefined);
  }, [viewport]);
  useEffect(() => {
    const token = nextSectionToken();
    if (!viewport || !plater || !ctx.plane || groove.grooveMode) {
      viewport?.cutSection.set(null, false);
      return;
    }
    let cancelled = false;
    void (async () => {
      const out = await plater.cutSection(ctx.editingConnectors, fromBelow, token);
      if (cancelled) return;
      if (!out || out.length === 0) {
        viewport.cutSection.set(null, ctx.editingConnectors);
      } else {
        const fillLength = out[0];
        viewport.cutSection.set(
          { fill: out.subarray(1, 1 + fillLength), contour: out.subarray(1 + fillLength) },
          ctx.editingConnectors,
        );
      }
      viewport.render();
    })();
    return () => {
      cancelled = true;
      viewport.cutSection.set(null, false);
    };
  }, [viewport, plater, ctx.plane, groove.grooveMode, ctx.editingConnectors, fromBelow]);
  useEffect(() => {
    viewport?.cutPlane.setHidden(ctx.editingConnectors || halves);
    return () => viewport?.cutPlane.setHidden(false);
  }, [viewport, ctx.editingConnectors, halves]);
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
    <section
      className="popup cut-panel"
      aria-labelledby={titleId}
      data-cut-from-below={fromBelow ? "true" : "false"}
      onPointerDown={groove.holdSlider}
    >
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
