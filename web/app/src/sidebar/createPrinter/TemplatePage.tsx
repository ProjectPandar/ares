import type { ReactNode } from "react";
import { QuestionBox } from "../createFilamentPrompts";
import type { CreatePrinterState } from "./useCreatePrinter";
import "./createPrinter.css";

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="create-row">
      <span>{label}</span>
      <div className="create-row-controls">{children}</div>
    </div>
  );
}

export function TemplatePage({ s }: { s: CreatePrinterState }) {
  return (
    <>
      <Row label="Printer Preset">
        <div className="create-column">
          <span>Create Based on Current Printer</span>
          <div className="create-template-pair">
            <select
              className={s.page2Vendor ? "option-select" : "option-select create-prompt"}
              aria-label="Printer Preset Vendor"
              value={s.page2Vendor}
              onChange={(event) => {
                s.setPage2Vendor(event.target.value);
                s.resetRewritten();
              }}
            >
              <option value="">Select Vendor</option>
              {(s.page2Choices?.vendors ?? []).map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
            <select
              className={s.page2Model ? "option-select" : "option-select create-prompt"}
              aria-label="Printer Preset Model"
              value={s.page2Model}
              onChange={(event) => {
                s.setPage2Model(event.target.value);
                const chosen = s.page2Choices?.models.find((entry) => entry.label === event.target.value);
                s.setCompatible(undefined);
                s.setFilaments([]);
                s.setProcesses([]);
                if (chosen) {
                  s.setBasePrinter(chosen.preset);
                  s.resetRewritten();
                  const selected = s.choices?.printers.find((entry) => entry.name === chosen.preset);
                  s.setTemplate(Boolean(selected?.default_template));
                }
              }}
            >
              <option value="">Select Model</option>
              {(s.page2Choices?.models ?? []).map((entry) => (
                <option key={entry.label} value={entry.label}>
                  {entry.label}
                </option>
              ))}
            </select>
          </div>
        </div>
      </Row>
      <Row label="Presets">
        <div className="create-column" role="radiogroup" aria-label="Presets">
          <label className="check">
            <input
              type="radio"
              checked={s.template}
              disabled={s.templateDisabled}
              onClick={() => {
                if (!s.templateDisabled) {
                  s.setTemplate(true);
                  s.setFilaments([]);
                  s.setProcesses([]);
                }
              }}
              readOnly
            />
            <span>Create from Template</span>
          </label>
          <label className="check">
            <input
              type="radio"
              checked={!s.template}
              onClick={() => {
                s.setTemplate(false);
                s.setFilaments([]);
                s.setProcesses([]);
              }}
              readOnly
            />
            <span>Create Based on Current Printer</span>
          </label>
        </div>
      </Row>
      <div className="create-list-box" role="group" aria-label="Filament Preset Template">
        <div className="create-list-title">Filament Preset Template</div>
        <div className="create-list-grid">
          {s.availableFilaments.map((name) => (
            <label key={name} className="check">
              <input
                type="checkbox"
                checked={s.filaments.includes(name)}
                onChange={(event) => s.toggle(s.filaments, s.setFilaments, name, event.target.checked)}
              />
              <span>{name}</span>
            </label>
          ))}
        </div>
        <div className="create-list-actions">
          <button type="button" className="create-text-button" onClick={() => s.setFilaments(s.availableFilaments)}>
            Select All
          </button>
          <button type="button" className="create-text-button" onClick={() => s.setFilaments([])}>
            Deselect All
          </button>
        </div>
      </div>
      <div className="create-list-box" role="group" aria-label="Process Preset Template">
        <div className="create-list-title">Process Preset Template</div>
        <div className="create-list-grid">
          {s.availableProcesses.map((name) => (
            <label key={name} className="check">
              <input
                type="checkbox"
                checked={s.processes.includes(name)}
                onChange={(event) => s.toggle(s.processes, s.setProcesses, name, event.target.checked)}
              />
              <span>{name}</span>
            </label>
          ))}
        </div>
        <div className="create-list-actions">
          <button type="button" className="create-text-button" onClick={() => s.setProcesses(s.availableProcesses)}>
            Select All
          </button>
          <button type="button" className="create-text-button" onClick={() => s.setProcesses([])}>
            Deselect All
          </button>
        </div>
      </div>
      {s.question && (
        <QuestionBox
          message={s.question!.message}
          busy={false}
          noLabel={s.question!.noLabel}
          onNo={() => s.question!.resolve(false)}
          onYes={() => s.question!.resolve(true)}
        />
      )}
    </>
  );
}
