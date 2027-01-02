import type { CutConnectorValidation } from "@ares-slicer/wasm";

/** `GLGizmoCut3D::render_input_window_warning` (`GLGizmoCut.cpp:3193-3222`). */
export function CutWarnings({
  validation,
  keepAny,
  grooveInvalid = false,
}: {
  validation: CutConnectorValidation | null;
  keepAny: boolean;
  grooveInvalid?: boolean;
}) {
  const invalid = validation && validation.invalid.length > 0;
  const keepWarning = !keepAny;
  const contourWarning = validation !== null && !validation.validContour;
  if (!invalid && !keepWarning && !contourWarning && !grooveInvalid) return null;
  return (
    <div className="cut-warnings">
      {invalid && (
        <p role="status" className="cut-warning">
          Warning: Invalid connectors detected:
          {validation.outsideContour > 0 && (
            <span>
              {" "}
              - {validation.outsideContour} connector{validation.outsideContour === 1 ? " is" : "s are"} out of cut
              contour
            </span>
          )}
          {validation.outsideObject > 0 && (
            <span>
              {" "}
              - {validation.outsideObject} connector{validation.outsideObject === 1 ? " is" : "s are"} out of object
            </span>
          )}
          {validation.overlap && <span> - Some connectors are overlapped</span>}
        </p>
      )}
      {keepWarning && <p className="cut-warning">Warning: Select at least one object to keep after cutting.</p>}
      {contourWarning ? (
        <p className="cut-warning">Warning: Cut plane is placed out of object</p>
      ) : (
        grooveInvalid && <p className="cut-warning">Warning: Cut plane with groove is invalid</p>
      )}
    </div>
  );
}
