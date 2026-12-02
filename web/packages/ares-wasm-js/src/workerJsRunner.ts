export async function loadJsRunner(url: string | undefined): Promise<Uint8Array> {
  if (url === undefined) throw new Error("JavaScript plugin requires a runner asset URL");
  const response = await fetch(url);
  if (!response.ok || response.body === null) {
    throw new Error(`JavaScript runner asset could not be loaded (${response.status})`);
  }
  const bytes = new Uint8Array(2 << 20);
  let size = 0;
  const reader = response.body.getReader();
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) return bytes.subarray(0, size);
      if (size + value.length > bytes.length) {
        await reader.cancel();
        throw new Error("JavaScript runner asset exceeds the size limit");
      }
      bytes.set(value, size);
      size += value.length;
    }
  } finally {
    reader.releaseLock();
  }
}
