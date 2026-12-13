import wasmInit, { IncrementalSession, list_presets_json } from "../../../pkg/eleganchart_wasm.js";
import wasmUrl from "../../../pkg/eleganchart_wasm_bg.wasm?url";

interface WorkerInitRequest {
  type: "init";
}

interface WorkerRenderRequest {
  type: "render";
  rev: number;
  input: string;
  from: string;
  format: string;
  options: Record<string, unknown>;
}

type WorkerRequest = WorkerInitRequest | WorkerRenderRequest;

let session: IncrementalSession | null = null;
let readyPromise: Promise<void> | null = null;

async function ensureReady(): Promise<void> {
  if (!readyPromise) {
    readyPromise = (async () => {
      await wasmInit({ module_or_path: wasmUrl });
      session = new IncrementalSession();
    })().catch((err) => {
      readyPromise = null;
      throw err;
    });
  }
  await readyPromise;
}

self.addEventListener("message", async (ev: MessageEvent<WorkerRequest>) => {
  const msg = ev.data;
  try {
    await ensureReady();
    if (msg.type === "init") {
      const catalog = JSON.parse(list_presets_json());
      self.postMessage({ type: "ready", catalog });
      return;
    }

    if (msg.type === "render" && session) {
      const t0 = performance.now();
      const raw = session.render_json(
        msg.input,
        msg.from,
        msg.format,
        JSON.stringify(msg.options ?? {}),
      );
      const durationMs = Math.round((performance.now() - t0) * 100) / 100;
      const parsed = JSON.parse(raw);
      self.postMessage({
        type: "result",
        rev: msg.rev,
        format: msg.format,
        durationMs,
        ...parsed,
      });
    }
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    self.postMessage({
      type: "result",
      rev: msg.type === "render" ? msg.rev : 0,
      ok: false,
      recovered: false,
      cached: false,
      family: null,
      title: null,
      output: null,
      durationMs: 0,
      diagnostics: [
        {
          line: null,
          column: null,
          severity: "error",
          message: `Worker failure: ${message}`,
          snippet: null,
        },
      ],
    });
  }
});
