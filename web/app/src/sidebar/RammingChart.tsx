import type { RammingState } from "@ares-slicer/wasm";
import { type PointerEvent, useRef } from "react";

/** The chart's rectangle, 430 x 310 beside 50 pixels for the axes (`RammingChart.hpp:27-31`). */
const LEFT = 50;
const WIDTH = 430;
const HEIGHT = 310;
const LEGEND = 50;
const RIGHT = LEFT + WIDTH - 1;
const BOTTOM = HEIGHT - 1;
const MAX_SPEED = 60;
/** The points' diameter, the width of an "m" (`RammingChart.cpp:24-28`). */
const SIDE = 11;
const TICK = 5;
/** A finger needs more room than the original's 11 pixels. */
const TOUCH_REACH = 22;
const SPEED_MARKS = [0, 10, 20, 30, 40, 50];

/** `Chart::math_to_screen`. */
const columnOf = (time: number, seconds: number) => LEFT + Math.trunc(seconds * (WIDTH / time));
const rowOf = (speed: number) => BOTTOM - Math.trunc(speed * (HEIGHT / MAX_SPEED));

/** Tenths of a second, at least 50 pixels apart, summed as floats (`RammingChart.cpp:77-87`). */
function timeMarks(time: number) {
  const marks: { x: number; label: string }[] = [];
  for (let seconds = 0; seconds < time; seconds = Math.fround(seconds + Math.fround(0.1))) {
    const x = columnOf(time, seconds);
    const last = marks.at(-1);
    if (last && x - last.x < LEGEND) continue;
    marks.push({ x, label: seconds === 0 ? "0" : seconds.toFixed(1) });
  }
  return marks;
}

/** Green up to half the height, then towards red (`RammingChart.cpp:45-49`). */
function columnColour(y: number) {
  const heat = Math.trunc((444 * (BOTTOM - y)) / HEIGHT);
  return `rgb(${Math.min(222, heat)} ${222 - Math.max(heat - 222, 0)} 60)`;
}

/** The value above a point, inside the chart, or below the point when there is no room (`RammingChart.cpp:111-138`). */
function ValueLabel({ x, y, speed }: { x: number; y: number; speed: number }) {
  const label = speed.toFixed(1);
  const width = label.length * 7 - 5;
  const height = 15;
  const left = Math.max(LEFT + 8, Math.min(RIGHT - width - 8, x - Math.trunc(width / 2)));
  const above = y - TICK - height - 8;
  const top = above - 8 < 0 ? y + TICK + 8 : above;
  return (
    <g className="ramming-value">
      <rect x={left - 4} y={top - 4} width={width + 8} height={height + 8} rx="2" />
      <text x={left + width / 2} y={top + 12} textAnchor="middle">
        {label}
      </text>
    </g>
  );
}

/** `Chart` (`RammingChart.cpp`): the ramming line with its draggable points. The engine computes the line. */
export function RammingChart({
  state,
  line,
  onDrag,
}: {
  state: RammingState;
  line: readonly number[];
  onDrag: (point: number, speed: number, constant: boolean) => void;
}) {
  const held = useRef<{ point: number; y: number; speed: number; constant: boolean } | null>(null);
  const time = state.samples * 0.25;
  if (time < 0.499)
    return (
      <svg className="ramming-chart" viewBox="0 0 480 360" role="img" aria-label="Ramming line">
        <rect className="ramming-area" x={LEFT} y="0" width={WIDTH} height={HEIGHT} />
        <text className="ramming-none" x={LEFT + WIDTH / 2} y={HEIGHT / 2} textAnchor="middle">
          NO RAMMING AT ALL
        </text>
      </svg>
    );
  const points = state.points.map(([seconds, speed]) => ({
    seconds,
    speed,
    x: columnOf(time, seconds),
    y: rowOf(speed),
  }));
  const at = ({ currentTarget, clientX, clientY }: PointerEvent<SVGSVGElement>) => {
    const box = currentTarget.getBoundingClientRect();
    const scale = box.width / (LEFT + WIDTH);
    return { x: Math.floor((clientX - box.left) / scale), y: Math.floor((clientY - box.top) / scale) };
  };
  const press = (event: PointerEvent<SVGSVGElement>) => {
    const { x, y } = at(event);
    if (event.button !== 0 || x < LEFT || x > RIGHT || y < 0 || y > BOTTOM) return;
    const reach = event.pointerType === "mouse" ? TICK : TOUCH_REACH;
    const [nearest] = points
      .map((point, index) => ({ index, away: Math.max(Math.abs(point.x - x), Math.abs(point.y - y)) }))
      .filter(({ away }) => away <= reach)
      .sort((a, b) => a.away - b.away);
    if (!nearest) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    const constant = (event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey;
    held.current = { point: nearest.index, y, speed: points[nearest.index]!.speed, constant };
  };
  const move = (event: PointerEvent<SVGSVGElement>) => {
    const drag = held.current;
    if (!drag) return;
    const { x, y } = at(event);
    // Leaving the chart, less half a point, ends the drag (`RammingChart.cpp:172-176`).
    if (x < LEFT + TICK || x > RIGHT - TICK || y < TICK || y > BOTTOM - TICK) {
      held.current = null;
      return;
    }
    onDrag(drag.point, drag.speed - (y - drag.y) * (MAX_SPEED / HEIGHT), drag.constant);
  };
  const release = () => {
    held.current = null;
  };
  const columns = line.slice(0, -2);
  return (
    <svg
      className="ramming-chart"
      viewBox="0 0 480 360"
      role="img"
      aria-label="Ramming line"
      onPointerDown={press}
      onPointerMove={move}
      onPointerUp={release}
      onPointerCancel={release}
    >
      <rect className="ramming-area" x={LEFT} y="0" width={WIDTH} height={HEIGHT} />
      {columns.map((y, column) => (
        <path key={column} d={`M${LEFT + 1.5 + column} ${y}V${BOTTOM}`} stroke={columnColour(y)} />
      ))}
      <path className="ramming-line" d={`M${columns.map((y, column) => `${LEFT + column} ${y}`).join("L")}`} />
      {timeMarks(time).map(({ x, label }) => (
        <g key={x} className="ramming-mark">
          <path d={`M${x + 0.5} ${BOTTOM - TICK}V${BOTTOM + TICK + 1}`} />
          <text x={x} y={BOTTOM + 20} textAnchor="middle">
            {label}
          </text>
        </g>
      ))}
      {SPEED_MARKS.map((speed) => (
        <g key={speed} className="ramming-mark">
          <path d={`M${LEFT - TICK} ${rowOf(speed) + 0.5}H${LEFT + TICK + 1}`} />
          <text x={LEFT - 10} y={rowOf(speed) + 5} textAnchor="end">
            {speed}
          </text>
        </g>
      ))}
      <text x={(LEFT + RIGHT) / 2} y={BOTTOM + 42} textAnchor="middle">
        Time (s)
      </text>
      <text transform={`translate(12 ${BOTTOM / 2}) rotate(-90)`} textAnchor="middle">
        Volumetric speed (mm³/s)
      </text>
      {points.map(({ x, y }, index) => (
        <circle key={index} data-testid="ramming-point" cx={x} cy={y} r={SIDE / 2} />
      ))}
      {points.map(({ seconds, speed, x, y }, index) =>
        seconds <= time && speed >= 0 && speed <= MAX_SPEED ? (
          <ValueLabel key={index} x={x} y={y} speed={speed} />
        ) : null,
      )}
    </svg>
  );
}
