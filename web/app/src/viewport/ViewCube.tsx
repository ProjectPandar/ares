import { useRef, useSyncExternalStore } from "react";
import type { ViewPreset } from "./camera";
import type { Viewport } from "./Viewport";

type Face = Exclude<ViewPreset, "iso" | "plate">;

/** Half the cube edge in cube units; `--cube-size` spans 56 of them. */
const HALF = 28;
/** The world axes from the front-left-bottom corner, in cube coordinates (CSS: y down, z to the viewer). */
const AXES = [
  { name: "x", direction: [1, 0, 0], length: 56 },
  { name: "y", direction: [0, 0, -1], length: 56 },
  { name: "z", direction: [0, -1, 0], length: 43 },
] as const;

/** The front view's camera turn: the identity rotation. */
const FRONT = [1, 0, 0, 0, 0, -1, 0, 1, 0];
const unsubscribed = () => () => undefined;

/** A cube face or hotspot: its centre and its local x and y axes in cube coordinates. */
type Quad = { centre: readonly number[]; x: readonly number[]; y: readonly number[] };
const TOP: Quad = { centre: [0, -HALF, 0], x: [1, 0, 0], y: [0, 0, 1] };
/** Each face's centre and the local x and y axes its label reads along; x cross y points out of the cube. */
const FACES: [Face, string, Quad][] = [
  ["top", "Top", TOP],
  ["bottom", "Bottom", { centre: [0, HALF, 0], x: [1, 0, 0], y: [0, 0, -1] }],
  ["front", "Front", { centre: [0, 0, HALF], x: [1, 0, 0], y: [0, 1, 0] }],
  ["rear", "Rear", { centre: [0, 0, -HALF], x: [-1, 0, 0], y: [0, 1, 0] }],
  ["left", "Left", { centre: [-HALF, 0, 0], x: [0, 0, 1], y: [0, 1, 0] }],
  ["right", "Right", { centre: [HALF, 0, 0], x: [0, 0, -1], y: [0, 1, 0] }],
];
/** The iso hotspot lies on the top face at the cube's top-front-left corner. */
const CORNER: Quad = { centre: [-HALF, -HALF, HALF], x: TOP.x, y: TOP.y };

/**
 * The screen directions of the cube's x, y and z for the camera's world-to-view rotation `turn`
 * (column-major): cube x is world X, cube y world -Z and cube z world -Y, and the screen's y runs
 * down where the view's runs up.
 */
function cubeColumns(turn: readonly number[]) {
  const [r00, r10, r20, r01, r11, r21, r02, r12, r22] = turn;
  return [
    [r00, -r10, r20],
    [-r02, r12, -r22],
    [-r01, r11, -r21],
  ];
}

/** The screen position of cube point `[x, y, z]` under the cube's `columns`. */
function project([x, y, z]: readonly number[], [cx, cy, cz]: number[][]): [number, number] {
  return [cx[0] * x + cy[0] * y + cz[0] * z, cx[1] * x + cy[1] * y + cz[1] * z];
}

/** The screen depth of cube point `[x, y, z]`: positive is towards the viewer. */
function depth([x, y, z]: readonly number[], [cx, cy, cz]: number[][]): number {
  return cx[2] * x + cy[2] * y + cz[2] * z;
}

/**
 * A quad's 2D transform: its button is centred on the cube's centre and `--cube-size` wide, so
 * `matrix()` maps the button's own x and y onto the projected axes and the `translate()` before it
 * moves its centre onto the projected centre (cube units).
 */
function quadTransform({ centre, x, y }: Quad, turn: number[][]): string {
  const [a, b] = project(x, turn);
  const [c, d] = project(y, turn);
  const [e, f] = project(centre, turn);
  const at = (value: number) => `calc(var(--cube-size) * ${value / (2 * HALF)})`;
  return `translate(${at(e)}, ${at(f)}) matrix(${a}, ${b}, ${c}, ${d}, 0, 0)`;
}

function Axes({ turn }: { turn: number[][] }) {
  const origin = project([-HALF, HALF, HALF], turn);
  return (
    <svg className="view-cube-axes" viewBox="-55 -47 110 94" aria-hidden="true">
      <defs>
        {AXES.map(({ name }) => (
          <marker
            key={name}
            id={`view-cube-arrow-${name}`}
            className={name}
            viewBox="0 0 8 8"
            refX="1"
            refY="4"
            markerWidth="3.2"
            markerHeight="3.2"
            markerUnits="strokeWidth"
            orient="auto"
          >
            <path d="M0 0L8 4L0 8z" fill="currentColor" />
          </marker>
        ))}
      </defs>
      {AXES.map(({ name, direction, length }) => {
        const tip = project(
          direction.map((value, index) => [-HALF, HALF, HALF][index] + value * length),
          turn,
        );
        const [dx, dy] = [tip[0] - origin[0], tip[1] - origin[1]];
        const projected = Math.hypot(dx, dy);
        // An axis along the view direction is a dot.
        if (projected < 1)
          return <circle key={name} className={name} cx={origin[0]} cy={origin[1]} r="3.5" fill="currentColor" />;
        return [
          <line
            key={name}
            className={name}
            x1={origin[0]}
            y1={origin[1]}
            x2={tip[0]}
            y2={tip[1]}
            stroke="currentColor"
            markerEnd={`url(#view-cube-arrow-${name})`}
          />,
          <text
            key={`${name}-label`}
            className={name}
            x={tip[0] + (dx / projected) * 11}
            y={tip[1] + (dy / projected) * 11}
            textAnchor="middle"
            dominantBaseline="central"
            fill="currentColor"
          >
            {name}
          </text>,
        ];
      })}
    </svg>
  );
}

/**
 * The camera view cube at the 3D view's bottom left: a face selects its view (`Camera::select_view`),
 * the top-front-left corner the iso view. The cube turns with the camera, and a drag on it orbits the
 * camera like a canvas drag (`GLCanvas3D::on_mouse` Dragging, `Camera::rotate_on_sphere`). Its
 * faces are the cube's orthographic projection, one 2D transform each, not CSS 3D: the compositor
 * dropped composited `backface-visibility: hidden` faces under the axes overlay.
 */
export function ViewCube({
  viewport,
  active,
  onView,
}: {
  viewport: Viewport | null;
  active: ViewPreset | null;
  onView: (preset: ViewPreset) => void;
  onFit: (target: "plate" | "objects") => void;
  canFitObjects: boolean;
}) {
  const turn = cubeColumns(
    useSyncExternalStore(viewport?.subscribeTurn ?? unsubscribed, () => viewport?.turn ?? FRONT),
  );
  // A press that moves past 3 px drags the cube, and the click that ends it selects no view.
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  return (
    <div className="view-cube-nav" role="toolbar" aria-label="Camera view" data-testid="view-toolbar">
      <div
        className="view-cube-stage"
        onPointerDown={(event) => {
          if (event.button === 0) drag.current = { x: event.clientX, y: event.clientY, moved: false };
        }}
        onPointerMove={(event) => {
          const press = drag.current;
          if (!press || !(event.buttons & 1)) return;
          const [dx, dy] = [event.clientX - press.x, event.clientY - press.y];
          if (!press.moved) {
            if (Math.hypot(dx, dy) < 3) return;
            press.moved = true;
            event.currentTarget.setPointerCapture(event.pointerId);
          }
          viewport?.orbit(dx, dy);
          [press.x, press.y] = [event.clientX, event.clientY];
        }}
        onClickCapture={(event) => {
          if (drag.current?.moved) event.stopPropagation();
          drag.current = null;
        }}
      >
        <div className="view-cube">
          {FACES.map(([preset, label, quad]) => (
            <button
              key={preset}
              className={`view-cube-face ${preset}`}
              style={{
                transform: quadTransform(quad, turn),
                visibility: depth(quad.centre, turn) > 0 ? "visible" : "hidden",
              }}
              aria-pressed={active === preset}
              title={`${label} view`}
              onClick={() => onView(preset)}
            >
              {label}
            </button>
          ))}
          <button
            className="view-cube-corner"
            style={{
              transform: quadTransform(CORNER, turn),
              visibility: depth(TOP.centre, turn) > 0 ? "visible" : "hidden",
            }}
            aria-pressed={active === "iso"}
            aria-label="Iso view"
            title="Iso view"
            onClick={() => onView("iso")}
          />
        </div>
        <Axes turn={turn} />
      </div>
    </div>
  );
}
