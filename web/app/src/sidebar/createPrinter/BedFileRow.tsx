import { useRef } from "react";
import "./bedFileRow.css";

/** One "Load..." row for the hot bed STL or SVG (`create_hot_bed_stl_item`, CreatePresetsDialog.cpp:2091-2142). */
export function BedFileRow({
  label,
  accept,
  text,
  onFile,
}: {
  label: string;
  accept: string;
  text: string;
  onFile: (file: File) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  return (
    <div className="field create-row">
      <span>{label}</span>
      <div className="bed-file-controls">
        <button className="button" type="button" aria-label={`${label} Load...`} onClick={() => input.current?.click()}>
          Load...
        </button>
        <input
          ref={input}
          type="file"
          accept={accept}
          hidden
          aria-label={label}
          onChange={(event) => {
            const file = event.target.files?.[0];
            event.target.value = "";
            if (file) onFile(file);
          }}
        />
        <span className="bed-file-name" title={text}>
          {text}
        </span>
      </div>
    </div>
  );
}
