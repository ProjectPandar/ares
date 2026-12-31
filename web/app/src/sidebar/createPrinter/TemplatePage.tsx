import { QuestionBox } from "../createFilamentPrompts";
import type { CreatePrinterState } from "./useCreatePrinter";

export function TemplatePage({ s }: { s: CreatePrinterState }) {
  return (
    <>
      <div className="field">
        <span>Printer Preset</span>
        <label className="field">
          <span>Select Vendor</span>
          <select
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
        </label>
        <label className="field">
          <span>Select Model</span>
          <select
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
        </label>
      </div>
      <div className="field" role="radiogroup" aria-label="Presets">
        <span>Presets</span>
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
      {s.plan && <p>Printer name: {s.plan.printer_name}</p>}
      <fieldset className="field">
        <legend>Filament Preset Template</legend>
        <button type="button" className="button" onClick={() => s.setFilaments(s.availableFilaments)}>
          Select All
        </button>
        <button type="button" className="button" onClick={() => s.setFilaments([])}>
          Deselect All
        </button>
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
      </fieldset>
      <fieldset className="field">
        <legend>Process Preset Template</legend>
        <button type="button" className="button" onClick={() => s.setProcesses(s.availableProcesses)}>
          Select All
        </button>
        <button type="button" className="button" onClick={() => s.setProcesses([])}>
          Deselect All
        </button>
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
      </fieldset>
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
