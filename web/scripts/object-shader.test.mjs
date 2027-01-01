import { expect, test } from "bun:test";
import { GOURAUD_FRAGMENT } from "../app/src/viewport/gouraud.ts";
import { GOURAUD_OUTLINE_FRAGMENT } from "../app/src/viewport/gouraudOutline.ts";
import { OBJECT_SURFACE_UNIFORMS } from "../app/src/viewport/objectShader.ts";
import { PHONG_FRAGMENT } from "../app/src/viewport/phong.ts";

test("slope highlights carry the 0.8 alpha from phong.fs and gouraud.fs", () => {
  const alphas = [...OBJECT_SURFACE_UNIFORMS.matchAll(/color\.a = ([0-9.]+);/g)].map((match) => match[1]);
  expect(alphas).toEqual(["0.8", "0.8"]);
  for (const shader of [GOURAUD_FRAGMENT, PHONG_FRAGMENT, GOURAUD_OUTLINE_FRAGMENT])
    expect(shader).toContain("objectSurfaceColor(");
});
