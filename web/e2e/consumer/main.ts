// A third-party app using the packed @ares-slicer/wasm tarball exactly as its README shows.
import { AresSlicer } from "@ares-slicer/wasm";
import AresWorker from "@ares-slicer/wasm/worker?worker";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";

const slicer = new AresSlicer({ worker: new AresWorker(), wasmUrl });
const input = document.querySelector("input")!;
const output = document.querySelector("output")!;

input.addEventListener("change", async () => {
  try {
    const bytes = new Uint8Array(await input.files![0].arrayBuffer());
    const scene = await slicer.loadScene(bytes);
    const catalogJson = await (await fetch("/system-presets.json")).text();
    const { gcode, toolpaths } = await slicer.sliceProject(bytes, undefined, {}, { catalogJson });
    if (!toolpaths) throw new Error("sliceProject returned no toolpaths");
    const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", gcode));
    const sha256 = Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("");
    const center = toolpaths.centerOfMass;
    const kinds = new Set<number>();
    for (let index = 0; index < center.headers.length; index += 4) kinds.add(center.headers[index]);
    const plateMass = center.sums.length > 0 ? center.sums[0] : 0;
    output.textContent = JSON.stringify({
      objects: scene.objects.length,
      bytes: gcode.length,
      sha256,
      centerOfMass: { count: center.count, kinds: [...kinds].sort(), plateMass },
    });
  } catch (error) {
    output.textContent = JSON.stringify({ error: String(error) });
  }
});
