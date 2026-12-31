import { BedFileRow } from "./BedFileRow";
import type { CreatePrinterState } from "./useCreatePrinter";

export function PrinterPage({ s }: { s: CreatePrinterState }) {
  return (
    <>
      <div className="field" role="radiogroup" aria-label="Create type">
        <label className="check">
          <input type="radio" checked={!s.createNozzle} onChange={() => s.setCreateNozzle(false)} />
          <span>Create Printer</span>
        </label>
        <label className="check">
          <input type="radio" checked={s.createNozzle} onChange={() => s.setCreateNozzle(true)} />
          <span>Create Nozzle for Existing Printer</span>
        </label>
      </div>
      {!s.createNozzle && (
        <label className="check">
          <input
            type="checkbox"
            aria-label="Can't find my printer model"
            checked={s.customModel}
            onChange={(event) => s.setCustomModel(event.target.checked)}
          />
          <span>Can't find my printer model</span>
        </label>
      )}
      {s.createNozzle ? (
        <label className="field">
          <span>Printer</span>
          <select
            aria-label="Printer"
            value={s.sourcePrinter}
            onChange={(event) => s.setSourcePrinter(event.target.value)}
          >
            <option value="">Select Printer</option>
            {(s.choices?.nozzle_models ?? []).map((modelName) => {
              const entry = s.choices?.printers.find((candidate) => candidate.model === modelName && candidate.root);
              return (
                <option key={modelName} value={entry?.name ?? modelName}>
                  {modelName}
                </option>
              );
            })}
          </select>
        </label>
      ) : s.customModel ? (
        <>
          <label className="field">
            <span>Input Custom Vendor</span>
            <input
              aria-label="Input Custom Vendor"
              value={s.customVendorName}
              onKeyDown={(event) => {
                const code = event.key === "Enter" ? 13 : event.key.length === 1 ? event.key.charCodeAt(0) : 0;
                if (code && s.blockedKeys.includes(code)) event.preventDefault();
              }}
              onChange={(event) => s.setCustomVendorName(event.target.value)}
            />
          </label>
          <label className="field">
            <span>Input Custom Model</span>
            <input
              aria-label="Input Custom Model"
              value={s.customModelName}
              onKeyDown={(event) => {
                const code = event.key === "Enter" ? 13 : event.key.length === 1 ? event.key.charCodeAt(0) : 0;
                if (code && s.blockedKeys.includes(code)) event.preventDefault();
              }}
              onChange={(event) => s.setCustomModelName(event.target.value)}
            />
          </label>
        </>
      ) : (
        <>
          <label className="field">
            <span>Vendor</span>
            <select aria-label="Printer Vendor" value={s.vendor} onChange={(event) => s.setVendor(event.target.value)}>
              <option value="">Select Vendor</option>
              {(s.options?.vendors ?? []).map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>Model</span>
            <select aria-label="Printer Model" value={s.model} onChange={(event) => s.setModel(event.target.value)}>
              <option value="">Select Model</option>
              {(s.options?.models.find(([name]) => name === s.vendor)?.[1] ?? []).map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>
        </>
      )}
      <label className="field">
        <span>Nozzle Diameter</span>
        {s.customNozzle ? (
          <input
            aria-label="Input Custom Nozzle Diameter"
            value={s.customNozzleValue}
            onKeyDown={(event) => {
              const code = event.key === "Enter" ? 13 : event.key.length === 1 ? event.key.charCodeAt(0) : 0;
              if (code && code !== 44 && code !== 46 && s.blockedKeys.includes(code)) event.preventDefault();
            }}
            onChange={(event) => s.setCustomNozzleValue(event.target.value)}
          />
        ) : (
          <select aria-label="Nozzle Diameter" value={s.nozzle} onChange={(event) => s.setNozzle(event.target.value)}>
            {(s.options?.nozzles ?? []).map((name) => (
              <option key={name} value={name}>
                {name} mm
              </option>
            ))}
          </select>
        )}
        <label className="check">
          <input
            type="checkbox"
            aria-label="Can't find my nozzle diameter"
            checked={s.customNozzle}
            onChange={(event) => s.setCustomNozzle(event.target.checked)}
          />
          <span>Can't find my nozzle diameter</span>
        </label>
      </label>
      {!s.createNozzle && (
        <>
          <label className="field">
            <span>Bed Size X</span>
            <input aria-label="Bed Size X" value={s.bedX} onChange={(event) => s.setBedX(event.target.value)} />
          </label>
          <label className="field">
            <span>Bed Size Y</span>
            <input aria-label="Bed Size Y" value={s.bedY} onChange={(event) => s.setBedY(event.target.value)} />
          </label>
          <label className="field">
            <span>Origin X</span>
            <input aria-label="Origin X" value={s.originX} onChange={(event) => s.setOriginX(event.target.value)} />
          </label>
          <label className="field">
            <span>Origin Y</span>
            <input aria-label="Origin Y" value={s.originY} onChange={(event) => s.setOriginY(event.target.value)} />
          </label>
          <BedFileRow
            label="Hot Bed STL"
            accept=".stl"
            text={s.bedModel.text}
            onFile={(file) => void s.chooseBedFile("model", file)}
          />
          <BedFileRow
            label="Hot Bed SVG"
            accept=".png,.svg"
            text={s.bedTexture.text}
            onFile={(file) => void s.chooseBedFile("texture", file)}
          />
          <label className="field">
            <span>Max Print Height</span>
            <input
              aria-label="Max Print Height"
              value={s.maxHeight}
              onChange={(event) => s.setMaxHeight(event.target.value)}
            />
          </label>
        </>
      )}
    </>
  );
}
