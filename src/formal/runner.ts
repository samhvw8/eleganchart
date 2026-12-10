import { type ChildProcess, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";
import {
  BUILTIN_PRESETS,
  type EdgeStyle,
  type LayoutDensity,
  type LayoutMode,
  type ThemeMode,
} from "../core/profiles.ts";
import { resolveNodeRenderOptions as resolveRenderOptions } from "../node/profile-loader.ts";
import { killGroup } from "./kill.ts";
import { shortName } from "./lean/ir.ts";
import { messageOf } from "./run.ts";

const TLA_USAGE = `Usage: eleganchart tla SPEC.tla [--config FILE] [--view FILE] [--preset NAME] [--layout MODE] [--edge-style STYLE] [--density MODE] [--theme MODE] [--profile NAME] [--out DIR]

Checks SPEC.tla with TLC/everystate and renders editorial SVG, interactive HTML, Mermaid, and report.md.
  --config FILE         TLC config (default: SPEC.cfg beside the spec).
  --view FILE           Module exporting state(vars), step(action, from, to), group(vars), colors, title.
  --preset NAME         Built-in preset (${Object.keys(BUILTIN_PRESETS).join(", ")}).
  --layout MODE         Placement mode: flow (default), bands, columns.
  --edge-style STYLE    Edge elbow style: rounded (default), sharp, curved.
  --density MODE        Layout spacing: compact, balanced (default), spacious.
  --theme MODE          Color scheme: auto (default), light, dark.
  --profile NAME        Built-in profile name or .json file.
  --out DIR             Output folder (must be new or empty; default: SPEC-chart).
Exit code: 0 when all rules hold, 1 when a rule breaks, 2 on error, 130/143 on signal.`;

const LEAN_USAGE = `Usage: eleganchart lean FILE.lean THEOREM [--view FILE] [--tactics] [--preset NAME] [--layout MODE] [--edge-style STYLE] [--density MODE] [--theme MODE] [--profile NAME] [--out DIR]

Elaborates FILE.lean and renders lemma dependency graph and proof tree to editorial SVG & HTML.
  --view FILE           Module exporting title, lemma(info), group(info), branch(info), caseLabel(tag, info).
  --tactics             Show raw Lean tactic lines inside proof-tree boxes.
  --preset NAME         Built-in preset (${Object.keys(BUILTIN_PRESETS).join(", ")}).
  --layout MODE         Placement mode: flow (default), bands, columns.
  --edge-style STYLE    Edge elbow style: rounded (default), sharp, curved.
  --density MODE        Layout spacing: compact, balanced (default), spacious.
  --theme MODE          Color scheme: auto (default), light, dark.
  --profile NAME        Built-in profile name or .json file.
  --out DIR             Output folder (must be new or empty; default: <short-theorem>-proof beside FILE.lean).
Exit code: 0 when clean, 1 on audit finding (sorry, error, open goal, native computation, axiom), 2 on error.`;

const sanitizeDirName = (name: string) => name.replace(/[^A-Za-z0-9._-]+/g, "_");
const codeOf = (error: unknown) =>
  error instanceof Error && "code" in error ? error.code : undefined;

export async function runFormalCommand(mode: "tla" | "lean", argv: string[]): Promise<number> {
  const usage = mode === "tla" ? TLA_USAGE : LEAN_USAGE;
  let stop: NodeJS.Signals | undefined;
  const handlers: Array<[NodeJS.Signals, () => void]> = [];
  const stopped = new Promise<void>((resolve) => {
    for (const name of ["SIGINT", "SIGTERM"] as const) {
      const fn = () => {
        stop ??= name;
        resolve();
      };
      handlers.push([name, fn]);
      process.on(name, fn);
    }
  });

  try {
    let parsed:
      | { mode: "tla"; specFile: string; configFile: string; viewFile?: string; theme: ThemeMode; profileArg: string; density: LayoutDensity; layout: LayoutMode; edgeStyle: EdgeStyle; out: string }
      | { mode: "lean"; leanFile: string; theorem: string; viewFile?: string; tactics: boolean; theme: ThemeMode; profileArg: string; density: LayoutDensity; layout: LayoutMode; edgeStyle: EdgeStyle; out: string };

    try {
      const args = parseArgs({
        args: argv,
        allowPositionals: true,
        options: {
          config: { type: "string" },
          view: { type: "string" },
          preset: { type: "string" },
          layout: { type: "string" },
          "edge-style": { type: "string" },
          density: { type: "string" },
          theme: { type: "string" },
          profile: { type: "string" },
          out: { type: "string" },
          tactics: { type: "boolean" },
          help: { type: "boolean", short: "h" },
        },
      });
      if (args.values.help) {
        console.log(usage);
        return 0;
      }
      const flags = args.values;
      const resolved = resolveRenderOptions({
        preset: flags.preset,
        layout: flags.layout as LayoutMode | undefined,
        edgeStyle: flags["edge-style"] as EdgeStyle | undefined,
        theme: flags.theme as ThemeMode | undefined,
        profile: flags.profile,
        density: flags.density as LayoutDensity | undefined,
      });
      const theme = resolved.theme;
      const density = resolved.density;
      const layout = resolved.layout;
      const edgeStyle = resolved.edgeStyle;
      const profileArg = flags.profile ?? resolved.profile?.name ?? "default";

      if (mode === "lean") {
        if (flags.config !== undefined) throw new Error("--config applies only to TLA+ specs.");
        if (args.positionals.length !== 2) throw new Error("Give FILE.lean and THEOREM.");
        const [leanFile, theorem] = args.positionals;
        const out =
          flags.out ??
          path.join(path.dirname(leanFile), `${sanitizeDirName(shortName(theorem))}-proof`);
        parsed = {
          mode: "lean",
          leanFile,
          theorem,
          viewFile: flags.view,
          tactics: flags.tactics === true,
          theme,
          profileArg,
          density,
          layout,
          edgeStyle,
          out,
        };
      } else {
        if (flags.tactics === true) throw new Error("--tactics applies only to Lean files.");
        if (args.positionals.length !== 1) throw new Error("Give one SPEC.tla.");
        const [specFile] = args.positionals;
        const configFile = flags.config ?? specFile.replace(/\.tla$/, ".cfg");
        const out = flags.out ?? specFile.replace(/\.tla$/, "-chart");
        parsed = { mode: "tla", specFile, configFile, viewFile: flags.view, theme, profileArg, density, layout, edgeStyle, out };
      }
    } catch (error) {
      console.error(`${messageOf(error)}\n\n${usage}`);
      return 2;
    }

    if (parsed.mode === "tla" && !fs.existsSync(parsed.configFile)) {
      throw new Error(`Cannot find the TLC config ${parsed.configFile}. Pass --config FILE.`);
    }
    if (
      parsed.mode === "lean" &&
      !process.env.STATECHART_LEAN_REPLAY &&
      !fs.existsSync(parsed.leanFile)
    ) {
      throw new Error(`Cannot find Lean file ${parsed.leanFile}.`);
    }
    if (parsed.mode === "lean" && parsed.viewFile && !fs.existsSync(parsed.viewFile)) {
      throw new Error(`Cannot find the view file ${parsed.viewFile}.`);
    }

    const { out } = parsed;
    let entries: string[] = [];
    let dest: string;
    try {
      entries = fs.readdirSync(out);
      dest = fs.realpathSync(out);
    } catch (error) {
      if (codeOf(error) !== "ENOENT") {
        throw new Error(
          `${out} cannot be the output folder. ${messageOf(error)}. Pass --out with a new folder.`,
          { cause: error },
        );
      }
      if (fs.lstatSync(out, { throwIfNoEntry: false })) {
        throw new Error(
          `${out} cannot be the output folder. It is a broken link. Pass --out with a new folder.`,
          { cause: error },
        );
      }
      dest = path.resolve(out);
    }
    if (entries.length) {
      throw new Error(
        `${out} is not empty. It has ${entries.sort()[0]}. The command writes only to a new or empty folder. Pass --out with a new folder.`,
      );
    }

    let base = path.dirname(dest);
    while (!fs.existsSync(base)) base = path.dirname(base);
    const stage = fs.mkdtempSync(path.join(base, `.${path.basename(dest)}.eleganchart-`));
    const done = path.join(stage, "done");
    let tmp: string | undefined;
    let janitor: ChildProcess | undefined;
    let exitCode: number;

    try {
      tmp = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-"));
      const runtime = process.versions.deno
        ? [
            "run",
            "--quiet",
            "--no-prompt",
            "--allow-read",
            "--allow-write",
            "--allow-run",
            "--allow-env",
          ]
        : process.execArgv;
      const workerArgs =
        parsed.mode === "lean"
          ? [
              "lean",
              stage,
              parsed.theme,
              parsed.profileArg,
              parsed.density,
              parsed.layout,
              parsed.edgeStyle,
              parsed.leanFile,
              parsed.theorem,
              parsed.tactics ? "1" : "0",
              ...(parsed.viewFile ? [parsed.viewFile] : []),
            ]
          : [
              "tla",
              stage,
              parsed.theme,
              parsed.profileArg,
              parsed.density,
              parsed.layout,
              parsed.edgeStyle,
              parsed.specFile,
              parsed.configFile,
              ...(parsed.viewFile ? [parsed.viewFile] : []),
            ];
      const worker = spawn(
        process.execPath,
        [...runtime, path.join(import.meta.dirname, "worker.ts"), ...workerArgs],
        {
          detached: true,
          stdio: ["ignore", "inherit", "inherit"],
          env: { ...process.env, TMPDIR: tmp, TEMP: tmp, TMP: tmp },
        },
      );
      janitor = spawn(
        process.execPath,
        [...runtime, path.join(import.meta.dirname, "janitor.ts"), String(worker.pid), stage, tmp],
        { detached: true, stdio: ["pipe", "ignore", "ignore"] },
      );
      const toJanitor = janitor.stdin;
      toJanitor?.on("error", () => {});
      const exited = new Promise<number>((resolve) =>
        worker.on("exit", (code) => {
          toJanitor?.write("exited\n");
          resolve(code ?? 2);
        }),
      );
      await Promise.race([stopped, exited]);
      const running = worker.exitCode === null && worker.signalCode === null;
      const groupOutlivesWorker = process.platform !== "win32";
      if (worker.pid !== undefined && (running || groupOutlivesWorker)) await killGroup(worker.pid);
      const verdict = await exited;
      if (stop) {
        console.error(`${stop} stopped the check, so the command wrote nothing.`);
        exitCode = 128 + os.constants.signals[stop];
      } else if (worker.signalCode) {
        console.error(`${worker.signalCode} killed the check, so the command wrote nothing.`);
        exitCode = 2;
      } else if ((verdict === 0 || verdict === 1) && fs.existsSync(done)) {
        fs.mkdirSync(path.dirname(dest), { recursive: true });
        try {
          fs.renameSync(done, dest);
        } catch (error) {
          if (codeOf(error) !== "ENOTEMPTY" && codeOf(error) !== "EEXIST") throw error;
          throw new Error(
            `${path.join(out, fs.readdirSync(dest).sort()[0])} appeared while the check ran, so the command wrote nothing. Pass --out with a new folder.`,
            { cause: error },
          );
        }
        process.stdout.write(fs.readFileSync(path.join(dest, "report.md")));
        console.log(`\nWrote ${out}`);
        exitCode = verdict;
      } else {
        exitCode = 2;
      }
    } finally {
      fs.rmSync(stage, { recursive: true, force: true });
      if (tmp) fs.rmSync(tmp, { recursive: true, force: true });
      janitor?.kill("SIGKILL");
    }
    return exitCode;
  } catch (error) {
    console.error(messageOf(error));
    return 2;
  } finally {
    for (const [name, fn] of handlers) process.off(name, fn);
  }
}
