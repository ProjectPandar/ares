import { describe, expect, test } from "bun:test";
import {
  analyzeScadProjectGraph,
  detectReferencedLibraries,
  normalizePosixPath,
  stripSingleCommonRoot,
} from "../app/src/state/scadGraph.ts";

const enc = (text) => new TextEncoder().encode(text);

describe("OpenSCAD project dependency graph", () => {
  test("normalizes relative paths and strips a shared archive root folder", () => {
    expect(normalizePosixPath("pkg\\sub/./part.scad")).toBe("pkg/sub/part.scad");
    expect(normalizePosixPath("a/b/../c.scad")).toBe("a/c.scad");
    const stripped = stripSingleCommonRoot([
      { path: "archive-v1/main.scad", bytes: enc("cube(5);") },
      { path: "archive-v1/lib/dims.scad", bytes: enc("w = 5;") },
    ]);
    expect(stripped.map((f) => f.path)).toEqual(["main.scad", "lib/dims.scad"]);
  });

  test("selects only in-degree-0 root entrypoints and marks imported STL/DXF assets", () => {
    const files = [
      {
        path: "main.scad",
        bytes: enc(`
          include <BOSL2/std.scad>
          // include <ignored.scad>
          include <config/dims.scad>
          use <./helpers/threads.scad>
          difference() {
            cuboid([w, w, w]);
            import("assets/cutout.stl");
          }
        `),
      },
      { path: "config/dims.scad", bytes: enc("w = 20;") },
      { path: "helpers/threads.scad", bytes: enc("module tap() {}") },
      { path: "assets/cutout.stl", bytes: new Uint8Array([1, 2, 3]) },
      { path: "standalone.stl", bytes: new Uint8Array([4, 5, 6]) },
    ];

    expect([...detectReferencedLibraries(files)]).toEqual(["BOSL2"]);
    const { entrypoints, referencedAssets } = analyzeScadProjectGraph(files);
    expect(entrypoints).toEqual(["main.scad"]);
    expect([...referencedAssets]).toEqual(["assets/cutout.stl"]);
  });

  test("keeps multiple unreferenced top-level parts while excluding shared modules", () => {
    const files = [
      { path: "box.scad", bytes: enc("include <shared.scad>\ncube(size_x);") },
      { path: "lid.scad", bytes: enc("include <shared.scad>\ncube([size_x, size_x, 2]);") },
      { path: "shared.scad", bytes: enc("use <MCAD/boxes.scad>\nsize_x = 15;") },
    ];

    expect([...detectReferencedLibraries(files)]).toEqual(["MCAD"]);
    const { entrypoints } = analyzeScadProjectGraph(files);
    expect(entrypoints).toEqual(["box.scad", "lid.scad"]);
  });
});
