import { assignSelectedFilament } from "../state/filamentAssignment";

let one: ReturnType<typeof setTimeout> | undefined;

/** `GLCanvas3D::on_char` (GLCanvas3D.cpp:4186-4208, 4682-4688): "1" waits half a second for the second digit of 10 to 16. */
export function pressFilamentDigit(digit: string) {
  if (digit === "1" && one === undefined) {
    one = setTimeout(() => {
      one = undefined;
      assignSelectedFilament(1);
    }, 500);
    return;
  }
  const slot = Number(digit) + (one !== undefined && digit < "7" ? 10 : 0);
  clearTimeout(one);
  one = undefined;
  assignSelectedFilament(slot);
}
