import type { CenterOfMassMarker, CenterOfMassView } from "./centerOfMass";

export function markerCenter(marker: CenterOfMassMarker): [number, number, number] {
  const { mass, moment } = marker.sum;
  return [moment[0] / mass, moment[1] / mass, moment[2] / mass];
}

function fix(value: number, digits: number): string {
  return (Object.is(value, -0) ? 0 : value).toFixed(digits);
}

function xyz(values: readonly number[], digits: number, unit: string): string {
  return `X: ${fix(values[0], digits)}, Y: ${fix(values[1], digits)}, Z: ${fix(values[2], digits)} ${unit}`;
}

/** `GLCanvas3D::CenterOfMass::render_details` title and row values (`GLCanvas3D.cpp:1312-1345`). */
export function detailsRows(marker: CenterOfMassMarker): { title: string; rows: [string, string][] } {
  const center = markerCenter(marker);
  const { mass, volume, second } = marker.sum;
  const spread = [0, 1, 2].map((axis) => Math.max(second[axis] / mass - center[axis] * center[axis], 0));
  const inertia = [mass * (spread[1] + spread[2]), mass * (spread[0] + spread[2]), mass * (spread[0] + spread[1])];
  const title =
    marker.kind === 0
      ? "Plate center of mass"
      : marker.kind === 3
        ? "Part center of mass"
        : marker.kind === 2
          ? "Support center of mass"
          : marker.assembly
            ? "Assembly center of mass"
            : "Object center of mass";
  const rows: [string, string][] = [
    ["Weight", `${fix(mass / 1000, 2)} g`],
    ["Volume", `${fix(volume / 1000, 2)} cm³`],
  ];
  if (marker.box.defined) {
    rows.push([
      "Center in bounding box",
      xyz(
        center.map((value, axis) => value - marker.box.min[axis]),
        2,
        "mm",
      ),
    ]);
    rows.push([
      "Bounding box size",
      xyz(
        marker.box.max.map((value, axis) => value - marker.box.min[axis]),
        2,
        "mm",
      ),
    ]);
  }
  rows.push([
    "Moment of inertia",
    xyz(
      inertia.map((value) => value / 1000),
      0,
      "g·mm²",
    ),
  ]);
  return { title, rows };
}

export function previewLine(view: CenterOfMassView, set: number): string | null {
  if (!view.preview) return null;
  return set === 0 ? "Finished print" : `Printed up to layer ${view.topLayer + 1}`;
}

export function detailsPayload(view: CenterOfMassView, marker: CenterOfMassMarker, set: number) {
  const { title, rows } = detailsRows(marker);
  return {
    title,
    preview: previewLine(view, set),
    rows: rows.map(([label, value]) => ({ label, value })),
  };
}

/** Builds the DOM panel rows; its close button is the only pointer-active part. */
export function fillDetails(
  container: HTMLDivElement,
  view: CenterOfMassView,
  marker: CenterOfMassMarker,
  set: number,
) {
  const { title, rows } = detailsRows(marker);
  const preview = previewLine(view, set);
  container.replaceChildren();
  container.setAttribute("aria-label", title);
  const header = document.createElement("div");
  header.className = "center-of-mass-details-header";
  const heading = document.createElement("span");
  heading.textContent = title;
  const close = document.createElement("button");
  close.type = "button";
  close.setAttribute("aria-label", "Close");
  close.textContent = "×";
  header.append(heading, close);
  container.append(header);
  if (preview) {
    const line = document.createElement("div");
    line.className = "center-of-mass-details-line";
    line.textContent = preview;
    container.append(line);
  }
  for (const [label, value] of rows) {
    const row = document.createElement("div");
    row.className = "center-of-mass-details-row";
    const name = document.createElement("span");
    name.textContent = label;
    const text = document.createElement("span");
    text.textContent = value;
    row.append(name, " ", text);
    container.append(row);
  }
}
