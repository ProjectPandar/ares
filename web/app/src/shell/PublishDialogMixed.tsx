import type { OptionMap } from "@ares-slicer/wasm";
import { mixedGradientCurve, sampleGradientCurve } from "../state/gradientCurve";
import { mixedComponents, rawSlot, slotColour } from "../state/publishDialogData";
import "./publishDialogMixed.css";

function ratiosOf(values: OptionMap, slot: number, count: number) {
  const parsed = rawSlot(values.filament_mixed_sublayer_ratios, slot)
    .split(",")
    .map((token) => Number.parseFloat(token))
    .filter((value) => Number.isFinite(value) && value > 0);
  if (parsed.length !== count) return Array.from({ length: count }, () => 1 / count);
  const total = parsed.reduce((sum, value) => sum + value, 0);
  return total > 0 ? parsed.map((value) => value / total) : parsed;
}

const percent = (ratio: number) => `${Math.round(ratio * 100)}%`;
const luminance = (hex: string) => {
  const value = hex.replace("#", "");
  if (!/^[0-9a-f]{6}$/i.test(value)) return 0;
  const [r, g, b] = [0, 2, 4].map((at) => Number.parseInt(value.slice(at, at + 2), 16));
  return 0.299 * r! + 0.587 * g! + 0.114 * b!;
};

function RatioBar({ colours, ratios }: { colours: string[]; ratios: number[] }) {
  return (
    <div className="publish-mixed-ratio" data-kind="ratio" role="img" aria-label="Mixed filament preview">
      <div className="publish-mixed-bar" style={{ background: `linear-gradient(90deg, ${colours[0]}, ${colours[1]})` }}>
        <span className="publish-mixed-divider" style={{ left: `${ratios[0]! * 100}%` }} />
      </div>
      <div className="publish-mixed-ends">
        <span>{percent(ratios[0]!)}</span>
        <span>{percent(ratios[1]!)}</span>
      </div>
    </div>
  );
}

function Segments({ colours, ratios }: { colours: string[]; ratios: number[] }) {
  return (
    <div className="publish-mixed-segments" data-kind="segments" role="img" aria-label="Mixed filament preview">
      {ratios.map((ratio, index) => {
        const colour = colours[index] ?? "#D9D9D9";
        const text = percent(ratio);
        const wide = ratio * 240 >= text.length * 7 + 8;
        return (
          <span
            key={`${index}-${colour}`}
            className="publish-mixed-segment"
            style={{
              width: `${ratio * 100}%`,
              background: colour,
              color: luminance(colour) > 140 ? "#262E30" : "#FFFFFF",
            }}
            title={`${index + 1}: ${text}`}
          >
            {wide ? text : ""}
          </span>
        );
      })}
    </div>
  );
}

function Triangle({ colours, ratios }: { colours: string[]; ratios: number[] }) {
  const v = [
    [80, 18],
    [18, 132],
    [142, 132],
  ];
  const x = ratios.reduce((sum, ratio, index) => sum + ratio * v[index]![0]!, 0);
  const y = ratios.reduce((sum, ratio, index) => sum + ratio * v[index]![1]!, 0);
  const labels = [
    { x: 80, y: 12, anchor: "middle" as const },
    { x: 8, y: 148, anchor: "start" as const },
    { x: 152, y: 148, anchor: "end" as const },
  ];
  return (
    <div className="publish-mixed-triangle" data-kind="triangle" role="img" aria-label="Mixed filament preview">
      <svg viewBox="0 0 160 160" width="160" height="160" aria-hidden="true">
        <defs>
          <clipPath id="publish-tri-clip">
            <polygon points="80,18 18,132 142,132" />
          </clipPath>
          {colours.map((colour, index) => (
            <radialGradient
              key={index}
              id={`publish-tri-${index}`}
              cx={v[index]![0]}
              cy={v[index]![1]}
              r="120"
              gradientUnits="userSpaceOnUse"
            >
              <stop offset="0%" stopColor={colour} stopOpacity="0.95" />
              <stop offset="100%" stopColor={colour} stopOpacity="0.08" />
            </radialGradient>
          ))}
        </defs>
        <g clipPath="url(#publish-tri-clip)">
          <rect x="0" y="0" width="160" height="160" fill="#FFFFFF" />
          {colours.map((_, index) => (
            <rect key={index} x="0" y="0" width="160" height="160" fill={`url(#publish-tri-${index})`} />
          ))}
          <g stroke="#CECECE" strokeWidth="1">
            {[0.25, 0.5, 0.75].map((t) => (
              <g key={t}>
                <line
                  x1={80 + (18 - 80) * t}
                  y1={18 + (132 - 18) * t}
                  x2={80 + (142 - 80) * t}
                  y2={18 + (132 - 18) * t}
                />
                <line x1={80 + (18 - 80) * t} y1={18 + (132 - 18) * t} x2={142 + (18 - 142) * t} y2={132} />
                <line x1={80 + (142 - 80) * t} y1={18 + (132 - 18) * t} x2={18 + (142 - 18) * t} y2={132} />
              </g>
            ))}
          </g>
        </g>
        <polygon points="80,18 18,132 142,132" fill="none" stroke="#262E30" strokeWidth="1.5" />
        <line x1={x - 5} y1={y} x2={x + 5} y2={y} stroke="#262E30" strokeWidth="1.2" />
        <line x1={x} y1={y - 5} x2={x} y2={y + 5} stroke="#262E30" strokeWidth="1.2" />
        <circle cx={x} cy={y} r="4.5" fill="#FFFFFF" stroke="#262E30" strokeWidth="1.5" />
      </svg>
      {ratios.map((ratio, index) => (
        <span
          key={index}
          className="publish-mixed-tri-label"
          style={{
            left: labels[index]!.x,
            top: labels[index]!.y,
            transform: `translate(${labels[index]!.anchor === "middle" ? "-50%" : labels[index]!.anchor === "end" ? "-100%" : "0"}, -50%)`,
          }}
        >
          {percent(ratio)}
        </span>
      ))}
    </div>
  );
}

function Gradient({ colours, values, slot }: { colours: string[]; values: OptionMap; slot: number }) {
  const left = 20;
  const top = 12;
  const width = 224;
  const height = 156;
  const curve = mixedGradientCurve(values, slot);
  const samples = Array.from({ length: 65 }, (_, index) => index / 64);
  const pointsA = samples.map((t) => [left + t * width, top + (1 - sampleGradientCurve(curve, t)) * height] as const);
  const pointsB = samples.map((t) => [left + t * width, top + sampleGradientCurve(curve, t) * height] as const);
  const line = (points: readonly (readonly [number, number])[]) =>
    points.map(([x, y], index) => `${index === 0 ? "M" : "L"}${x.toFixed(2)},${y.toFixed(2)}`).join(" ");
  const area = `${line(pointsA)} ${[...pointsB]
    .reverse()
    .map(([x, y]) => `L${x.toFixed(2)},${y.toFixed(2)}`)
    .join(" ")} Z`;
  return (
    <div className="publish-mixed-gradient" data-kind="gradient" role="img" aria-label="Mixed filament preview">
      <svg viewBox="0 0 260 200" width="260" height="200">
        <rect x="0" y="0" width="260" height="200" fill="#FFFFFF" />
        <rect x={left} y={top} width={width} height={height} fill="#EEEEEE" />
        <g stroke="#ACACAC" strokeWidth="1">
          {[0, 0.25, 0.5, 0.75, 1].map((t) => (
            <line key={t} x1={left} y1={top + t * height} x2={left + width} y2={top + t * height} />
          ))}
          {[0, 0.25, 0.5, 0.75, 1].map((t) => (
            <line key={t} x1={left + t * width} y1={top} x2={left + t * width} y2={top + height} />
          ))}
        </g>
        <path d={area} fill={colours[0]} fillOpacity="0.18" />
        <path d={line(pointsA)} fill="none" stroke={colours[0]} strokeWidth="4" strokeOpacity="0.85" />
        <path d={line(pointsB)} fill="none" stroke={colours[1]} strokeWidth="2" strokeOpacity="0.85" />
        <g stroke="#6B6B6B" strokeWidth="1" fill="#FFFFFF">
          {curve.map((anchor, index) => (
            <circle key={index} cx={left + anchor.x * width} cy={top + (1 - anchor.y) * height} r="4" />
          ))}
        </g>
      </svg>
    </div>
  );
}

/** Read-only mixed preview above the mixed slot's rows (`PublishSettingsDialog.cpp:599-646,1516-1668`). */
export function PublishMixedVisual({ values, slot }: { values: OptionMap; slot: number }) {
  const components = mixedComponents(values, slot);
  if (components.length < 2) return null;
  const colours = components.map((component) => slotColour(values, component - 1));
  const gradient = ["1", "true"].includes(rawSlot(values.filament_mixed_gradient, slot).toLowerCase());
  if (gradient) return <Gradient colours={colours} values={values} slot={slot} />;
  const ratios = ratiosOf(values, slot, components.length);
  if (components.length === 2 && colours.length === 2) return <RatioBar colours={colours} ratios={ratios} />;
  if (components.length === 3 && colours.length === 3) return <Triangle colours={colours} ratios={ratios} />;
  return <Segments colours={colours} ratios={ratios} />;
}
