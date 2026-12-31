import { useId } from "react";
import { isDefaultEmbossStyle, isEmbossTextEmpty } from "../state/embossText";
import { CommitNumberField, EmbossAdvancedFields } from "./EmbossFields";
import { EmbossFontRow } from "./EmbossFontRow";
import { useEmbossEditor } from "./useEmbossEditor";
import "./embossPanel.css";

/** The open Emboss window (`GLGizmoEmboss`): edits the selected text volume with a debounced preview. */
export function EmbossPanel({ onClose }: { onClose: () => void }) {
  const titleId = useId();
  const editor = useEmbossEditor(onClose);
  const { settings, metadata, unknown, disabled, prop } = editor;

  return (
    <section className="popup emboss-panel" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Emboss</h1>
        </div>
      </header>
      <div className="dialog-body">
        {editor.unknownMissing && (
          <div className="emboss-warning" role="alert">
            {`Can't load exactly same font ("${editor.unknownMissing}"). Application selected a similar one ("${
              metadata?.faceName ?? editor.pendingPath
            }"). You have to specify font for enable edit text.`}
          </div>
        )}
        {editor.error && (
          <div className="emboss-warning" role="alert">
            {editor.error}
          </div>
        )}
        <label className="emboss-field">
          <span>Text</span>
          <textarea
            aria-label="Text"
            rows={2}
            disabled={disabled || !settings}
            value={settings?.text ?? ""}
            onChange={(event) => editor.update({ text: event.target.value })}
          />
        </label>
        {!unknown && settings && isEmbossTextEmpty(settings.text) && (
          <div className="emboss-warning" role="status">
            Embossed text cannot contain only white spaces.
          </div>
        )}
        {!unknown && editor.missingChars && (
          <div className="emboss-warning" role="status">
            Text contains character glyph (represented by '?') unknown by font.
          </div>
        )}
        <EmbossFontRow
          fonts={editor.fonts}
          path={settings?.style.path ?? ""}
          unknown={unknown}
          pendingPath={editor.pendingPath}
          bold={editor.bold}
          italic={editor.italic}
          disabled={!editor.ready}
          onSelect={(path) => void editor.selectFont(path)}
          onAdd={(file) => void editor.addFont(file)}
          onApply={editor.applyPending}
          onBold={() => void editor.toggleBold()}
          onItalic={() => void editor.toggleItalic()}
        />
        <div className="emboss-grid">
          <CommitNumberField
            label="Height"
            value={prop?.sizeInMm ?? null}
            min={0.1}
            max={1000}
            step={0.1}
            unit="mm"
            disabled={disabled || !prop}
            onCommit={(value) => value !== null && editor.updateProp({ sizeInMm: value })}
          />
          <CommitNumberField
            label="Depth"
            value={settings?.depth ?? null}
            min={0.01}
            max={10000}
            step={0.1}
            unit="mm"
            disabled={disabled || !settings}
            onCommit={(value) => value !== null && editor.update({ depth: value })}
          />
        </div>
        <label className="emboss-field emboss-check">
          <span>Per glyph</span>
          <input
            type="checkbox"
            aria-label="Per glyph"
            checked={prop?.perGlyph ?? false}
            disabled={disabled || !prop || (editor.onlyPart && !prop?.perGlyph)}
            onChange={(event) => editor.updateProp({ perGlyph: event.target.checked })}
          />
        </label>
        <CommitNumberField
          label="From surface"
          value={settings?.fromSurface ?? null}
          min={-(settings?.depth ?? 1) * 2}
          max={(settings?.depth ?? 1) * 2}
          step={0.1}
          unit="mm"
          disabled={disabled || !settings || editor.onlyPart}
          onCommit={(value) => void editor.setFromSurface(value)}
        />
        <details className="emboss-advanced">
          <summary>Advanced</summary>
          {prop && (
            <EmbossAdvancedFields
              prop={prop}
              metadata={metadata}
              multiline={editor.multiline}
              disabled={disabled}
              onChange={editor.updateProp}
            />
          )}
        </details>
        {!editor.onlyPart && settings && (
          <fieldset className="emboss-operation" disabled={disabled || editor.changingType}>
            <legend>Operation</legend>
            {editor.operations.map(([value, label]) => (
              <label key={value}>
                <input
                  type="radio"
                  name="emboss-operation"
                  value={value}
                  checked={editor.currentType === value}
                  onChange={() => void editor.changeType(value)}
                />
                {label}
              </label>
            ))}
          </fieldset>
        )}
        <div className="emboss-actions">
          <button
            type="button"
            className="button"
            disabled={!editor.ready || !settings || isDefaultEmbossStyle(settings.style, settings.depth)}
            onClick={() => void editor.reset()}
          >
            Reset
          </button>
          <button type="button" className="button" disabled={!editor.ready} onClick={() => void editor.done()}>
            Done
          </button>
        </div>
      </div>
    </section>
  );
}
