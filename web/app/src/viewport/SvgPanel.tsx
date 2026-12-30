import { useId } from "react";
import { CommitNumberField } from "./EmbossFields";
import { SvgFileRow } from "./SvgFileRow";
import { SvgSizeRow } from "./SvgSizeRow";
import { useSvgEditor } from "./useSvgEditor";
import "./embossPanel.css";

/** The open SVG window (`GLGizmoSVG::draw_window`, `GLGizmoSVG.cpp:1348-2113`). */
export function SvgPanel({ onClose }: { onClose: () => void }) {
  const titleId = useId();
  const editor = useSvgEditor(onClose);
  const { settings, ready, error, changingType } = editor;
  const disabled = !ready || !settings;
  return (
    <section className="popup emboss-panel svg-panel" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>SVG</h1>
        </div>
      </header>
      <div className="dialog-body">
        {error && (
          <div className="emboss-warning" role="alert">
            {error}
          </div>
        )}
        {settings && (
          <>
            <img
              className={`svg-preview${settings.warnings.length ? " warning" : ""}`}
              alt="SVG preview"
              src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(editor.fileText)}`}
            />
            <SvgFileRow
              path={settings.path}
              fileName={editor.fileName}
              warnings={settings.warnings}
              disabled={disabled}
              onChangeFile={(file) => void editor.changeFile(file)}
              onForget={() => void editor.forgetPath()}
              onSaveAs={() => void editor.saveAs()}
              onBake={() => void editor.bake()}
            />
            <CommitNumberField
              label="Depth"
              value={settings.depth}
              min={0.01}
              max={10000}
              step={1}
              unit="mm"
              disabled={disabled}
              onCommit={(value) => editor.setDepth(value)}
            />
            <SvgSizeRow
              settings={settings}
              keepRatio={editor.keepRatio}
              shapePoints={settings.shapePoints}
              disabled={disabled}
              canReset={editor.canReset}
              onKeepRatio={editor.setKeepRatio}
              onLockedWidth={editor.setLockedWidth}
              onWidth={(width) => editor.setSize(width, null)}
              onHeight={(height) => editor.setSize(null, height)}
              onReset={editor.resetScale}
            />
            <CommitNumberField
              label="From surface"
              value={settings.fromSurface ?? null}
              min={-settings.depth * 2}
              max={settings.depth * 2}
              step={0.1}
              unit="mm"
              disabled={disabled || editor.onlyPart}
              onCommit={(value) => void editor.setFromSurface(value)}
            />
            <div className="svg-mirror-row">
              <span className="svg-row-label">Mirror</span>
              <button
                type="button"
                className="button"
                aria-label="Mirror vertically"
                title="Mirror vertically"
                disabled={disabled}
                onClick={() => void editor.mirror("X")}
              >
                ⇅
              </button>
              <button
                type="button"
                className="button"
                aria-label="Mirror horizontally"
                title="Mirror horizontally"
                disabled={disabled}
                onClick={() => void editor.mirror("Y")}
              >
                ⇆
              </button>
            </div>
            {!editor.onlyPart && (
              <fieldset className="emboss-operation" disabled={disabled || changingType}>
                <legend>Operation</legend>
                {editor.operations.map(([value, label]) => (
                  <label key={value}>
                    <input
                      type="radio"
                      name="svg-operation"
                      value={value}
                      checked={editor.currentType === value}
                      onChange={() => void editor.changeType(value)}
                    />
                    {label}
                  </label>
                ))}
              </fieldset>
            )}
          </>
        )}
      </div>
    </section>
  );
}
