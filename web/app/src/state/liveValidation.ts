/** Debounced, serialized scheduler for live validation; independent of React and the worker. */

import type { PlacementNotices, SlicingWarning, ValidationErrorInfo, ValidationOutcome } from "@ares-slicer/wasm";

export interface LiveValidationTimers {
  setTimeout(callback: () => void, delayMs: number): number;
  clearTimeout(handle: number): void;
}

export interface LiveValidationUpdate<T> {
  active: boolean;
  /** State references that affect the validation result; compared by identity. */
  signature: readonly unknown[];
  run: () => Promise<T>;
  onResult: (result: T) => void;
  onClear?: () => void;
}

export interface LiveValidationSchedulerOptions {
  delayMs: number;
  canRun: () => boolean;
  isBusy: () => boolean;
  subscribeIdle: (listener: () => void) => () => void;
  timers?: LiveValidationTimers;
}

const browserTimers: LiveValidationTimers = {
  setTimeout: (callback, delayMs) => globalThis.setTimeout(callback, delayMs),
  clearTimeout: (handle) => globalThis.clearTimeout(handle),
};

function sameSignature(left: readonly unknown[], right: readonly unknown[]): boolean {
  return left.length === right.length && left.every((value, index) => Object.is(value, right[index]));
}

export class LiveValidationScheduler<T> {
  readonly #options: LiveValidationSchedulerOptions;
  readonly #timers: LiveValidationTimers;
  #current: LiveValidationUpdate<T> | null = null;
  #lastApplied: readonly unknown[] | null = null;
  #lastCleared: readonly unknown[] | null = null;
  #timer: number | undefined;
  #inFlight = false;
  #unsubscribeIdle: (() => void) | undefined;
  #disposed = false;

  constructor(options: LiveValidationSchedulerOptions) {
    this.#options = options;
    this.#timers = options.timers ?? browserTimers;
  }

  update(input: LiveValidationUpdate<T>): void {
    if (this.#disposed) return;
    if (!input.active) {
      this.#current = input;
      this.#clearTimer();
      this.#cancelIdleWait();
      this.#lastApplied = null;
      if (!this.#lastCleared || !sameSignature(this.#lastCleared, input.signature)) {
        this.#lastCleared = input.signature;
        input.onClear?.();
      }
      return;
    }
    const same = this.#current?.active === true && sameSignature(this.#current.signature, input.signature);
    this.#current = input;
    this.#lastCleared = null;
    if (same) {
      const applied = this.#lastApplied !== null && sameSignature(this.#lastApplied, input.signature);
      if (!this.#inFlight && this.#timer === undefined && !applied) this.#schedule();
      return;
    }
    this.#cancelIdleWait();
    if (this.#inFlight) {
      this.#clearTimer();
      return;
    }
    this.#schedule();
  }

  dispose(): void {
    this.#disposed = true;
    this.#clearTimer();
    this.#cancelIdleWait();
  }

  #schedule(): void {
    this.#clearTimer();
    if (!this.#current?.active) return;
    this.#timer = this.#timers.setTimeout(() => {
      this.#timer = undefined;
      this.#pump();
    }, this.#options.delayMs);
  }

  #clearTimer(): void {
    if (this.#timer === undefined) return;
    this.#timers.clearTimeout(this.#timer);
    this.#timer = undefined;
  }

  #cancelIdleWait(): void {
    this.#unsubscribeIdle?.();
    this.#unsubscribeIdle = undefined;
  }

  #waitIdle(): void {
    if (this.#unsubscribeIdle) return;
    this.#unsubscribeIdle = this.#options.subscribeIdle(() => {
      this.#unsubscribeIdle = undefined;
      this.#schedule();
    });
  }

  #pump(): void {
    if (this.#disposed || this.#inFlight) return;
    const input = this.#current;
    if (!input?.active) return;
    if (!this.#options.canRun()) return;
    if (this.#options.isBusy()) {
      this.#waitIdle();
      return;
    }
    const signature = input.signature;
    this.#inFlight = true;
    let applied = false;
    let promise: Promise<T>;
    try {
      promise = Promise.resolve(input.run());
    } catch {
      this.#inFlight = false;
      this.#lastApplied = signature;
      return;
    }
    promise
      .then(
        (result) => {
          if (this.#disposed) return;
          const current = this.#current;
          if (!current?.active || !sameSignature(current.signature, signature)) return;
          this.#lastApplied = signature;
          applied = true;
          current.onResult(result);
        },
        () => undefined,
      )
      .finally(() => {
        this.#inFlight = false;
        if (this.#disposed) return;
        const current = this.#current;
        if (!current?.active) return;
        if (sameSignature(current.signature, signature)) {
          if (!applied) this.#lastApplied = signature;
          return;
        }
        if (
          (this.#lastApplied === null || !sameSignature(current.signature, this.#lastApplied)) &&
          this.#timer === undefined
        ) {
          this.#schedule();
        }
      });
  }
}

export interface LiveValidationFailure {
  message: string;
  target?: ValidationErrorInfo["target"];
  bedFilament?: ValidationErrorInfo["bedFilament"];
  placement?: PlacementNotices;
  validation?: boolean;
}

/** True when the live check blocks slicing (`can_slice` / `model_fits`). */
export function liveValidationHasError(result: ValidationOutcome | undefined): boolean {
  const placement = result?.placement;
  return Boolean(
    result?.error ||
    placement?.objectClashed ||
    placement?.leftExtruder ||
    placement?.rightExtruder ||
    placement?.plate?.filamentPrintable ||
    placement?.plate?.mixedFilamentBrokenUsed,
  );
}

export interface LiveValidationState {
  plate: number;
  result: ValidationOutcome;
}

/** Builds the stored live-validation state from a slice result or failure. */
export function liveValidationFromSlice({
  plate,
  warnings,
  failure,
}: {
  plate: number;
  warnings: readonly SlicingWarning[];
  failure?: LiveValidationFailure;
}): LiveValidationState | undefined {
  const validationWarnings = warnings.filter(
    (warning): warning is Extract<SlicingWarning, { kind: "validation" }> => warning.kind === "validation",
  );
  const error: ValidationErrorInfo | undefined = failure?.validation
    ? {
        message: failure.message,
        ...(failure.target === undefined ? {} : { target: failure.target }),
        ...(failure.bedFilament === undefined ? {} : { bedFilament: failure.bedFilament }),
        validation: true,
      }
    : undefined;
  const placement = failure?.placement;
  if (!error && validationWarnings.length === 0 && (!placement || Object.keys(placement).length === 0))
    return undefined;
  return {
    plate,
    result: {
      warnings: validationWarnings,
      ...(error === undefined ? {} : { error }),
      ...(placement === undefined || Object.keys(placement).length === 0 ? {} : { placement }),
    },
  };
}
