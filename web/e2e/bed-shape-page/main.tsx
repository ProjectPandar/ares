import { importFile } from "../../app/src/state/actions";
void importFile;
// Public component entry of the Bed Shape dialog: the test mounts <BedShapeDialog> with its props.
import { useState } from "react";
import { createRoot } from "react-dom/client";
import "../../app/src/styles.css";
import type { BedShapeAccept } from "@ares-slicer/wasm";
import { BedShapeDialog } from "../../app/src/shell/BedShapeDialog";

const params = new URLSearchParams(location.search);
const points = params.has("points")
  ? (JSON.parse(params.get("points")!) as [number, number][])
  : ([
      [0, 0],
      [200, 0],
      [200, 200],
      [0, 200],
    ] as [number, number][]);
const texture = params.get("texture") ?? "";
const model = params.get("model") ?? "";

function Page() {
  const [open, setOpen] = useState(true);
  const [result, setResult] = useState("");
  return (
    <>
      <output data-testid="bed-shape-result">{result}</output>
      {open && (
        <BedShapeDialog
          points={points}
          texture={texture}
          model={model}
          onAccept={(value: BedShapeAccept | null) => {
            setResult(JSON.stringify(value));
            setOpen(false);
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}

createRoot(document.getElementById("root")!).render(<Page />);
