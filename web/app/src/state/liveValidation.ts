/** Debounced, serialized scheduler for live validation; independent of React and the worker. */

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
      this.#pump();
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
