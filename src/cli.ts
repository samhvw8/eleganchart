import fs from "node:fs";
import path from "node:path";
import { parseArgs } from "node:util";
import {
  renderEditorialHtml,
  renderEditorialSvg,
  type EditorialPage,
  type EditorialSection,
} from "./core/editorial-svg.ts";
import { renderErHtml, renderErSvg } from "./core/er-svg.ts";
import {
  BUILTIN_PRESETS,
  BUILTIN_PROFILES,
  resolveRenderOptions,
  type EdgeStyle,
  type LayoutDensity,
  type LayoutMode,
  type ThemeMode,
} from "./core/profiles.ts";
import { renderSequenceHtml, renderSequenceSvg } from "./core/sequence-svg.ts";
import {
  renderLayerStackHtml,
  renderLayerStackSvg,
  renderTimelineHtml,
  renderTimelineSvg,
} from "./core/timeline-svg.ts";
import { runFormalCommand } from "./formal/runner.ts";
import { parseJsonInput } from "./frontends/json.ts";
import { parseMermaidAny } from "./frontends/mermaid.ts";

const VERSION = "0.1.0";

const USAGE = `eleganchart ${VERSION} — editorial SVG & interactive HTML diagram engine

Usage:
  eleganchart render <file|-> [options]     Auto-detect input format (.mmd or .json)
  eleganchart mermaid <file|-> [options]    Render Mermaid (stateDiagram-v2, flowchart, sequence, er, class, timeline)
  eleganchart json <file|-> [options]       Render typed IR JSON (graph, page, sequence, er, timeline, layers)
  eleganchart tla <Spec.tla> [options]      Check TLA+ spec with everystate & draw statechart
  eleganchart lean <File.lean> <THM>        Audit Lean 4 theorem & draw proof tree
  eleganchart presets [--json]              List built-in one-flag presets, profiles & densities

Render options:
  --from <auto|mermaid|json>   Input format override (default: auto)
  --format <svg|html>          Output format (default: svg)
  --preset <name>              Built-in preset (${Object.keys(BUILTIN_PRESETS).join(", ")})
  --layout <mode>              Placement mode: flow (default), bands (horizontal rows), columns (vertical columns)
  --edge-style <style>         Edge elbow style: rounded (default), sharp (90deg corners), curved (bezier splines)
  --density <mode>             Layout spacing: compact, balanced (default), spacious
  --theme <auto|light|dark>    Color scheme (default: auto, or preset default)
  --profile <name|file.json>   Built-in (${Object.keys(BUILTIN_PROFILES).join(", ")}) or custom JSON profile
  --direction <LR|TD>          Layout direction override (graph / er)
  --title <text>               Diagram or HTML title override
  --out <file>                 Write output to file instead of stdout

Formal options (tla / lean):
  --config <file>              TLC config (tla only; default: SPEC.cfg)
  --view <file>                View module for plain-English labels & colors
  --tactics                    Show Lean tactic lines (lean only)
  --preset <name>              Built-in preset (${Object.keys(BUILTIN_PRESETS).join(", ")})
  --density <mode>             Layout spacing: compact, balanced, spacious
  --theme <auto|light|dark>    Color scheme for generated SVG & HTML
  --profile <name|file.json>   Theme profile for generated SVG & HTML
  --out <dir>                  Output folder (must be new or empty)

Other:
  -h, --help                   Show help
  -v, --version                Print version`;

function readInput(source: string): string {
  if (source === "-") {
    return fs.readFileSync(0, "utf8");
  }
  const abs = path.resolve(source);
  if (!fs.existsSync(abs)) {
    throw new Error(`Input file not found: ${source}`);
  }
  return fs.readFileSync(abs, "utf8");
}

function detectFormat(source: string, content: string, explicit: string): "mermaid" | "json" {
  if (explicit === "mermaid" || explicit === "json") return explicit;
  if (explicit !== "auto") {
    throw new Error(`Unsupported --from "${explicit}". Use auto, mermaid, or json.`);
  }
  if (source !== "-") {
    const ext = path.extname(source).toLowerCase();
    if (ext === ".json") return "json";
    if (ext === ".mmd" || ext === ".mermaid" || ext === ".md") return "mermaid";
  }
  const trimmed = content.trimStart();
  if (trimmed.startsWith("{") || trimmed.startsWith("[")) return "json";
  return "mermaid";
}

function runRenderCommand(forcedFrom: "auto" | "mermaid" | "json", argv: string[]): number {
  const args = parseArgs({
    args: argv,
    allowPositionals: true,
    options: {
      from: { type: "string", default: forcedFrom },
      format: { type: "string", default: "svg" },
      preset: { type: "string" },
      layout: { type: "string" },
      "edge-style": { type: "string" },
      density: { type: "string" },
      theme: { type: "string" },
      profile: { type: "string" },
      direction: { type: "string" },
      title: { type: "string" },
      out: { type: "string", short: "o" },
      help: { type: "boolean", short: "h" },
    },
  });

  if (args.values.help) {
    console.log(USAGE);
    return 0;
  }
  const source = args.positionals[0];
  if (!source) {
    throw new Error("Missing input path (or pass '-' to read stdin). Run with --help for usage.");
  }

  const format = args.values.format ?? "svg";
  if (format !== "svg" && format !== "html") {
    throw new Error(`Unsupported --format "${format}". Use svg or html.`);
  }

  const resolved = resolveRenderOptions({
    preset: args.values.preset,
    layout: args.values.layout as LayoutMode | undefined,
    edgeStyle: args.values["edge-style"] as EdgeStyle | undefined,
    theme: args.values.theme as ThemeMode | undefined,
    profile: args.values.profile,
    density: args.values.density as LayoutDensity | undefined,
  });
  const { theme, profile, density, layout, edgeStyle } = resolved;
  const renderOpts = { theme, profile, density, layout, edgeStyle };

  let dirOverride: "LR" | "TD" | undefined;
  if (args.values.direction !== undefined) {
    const up = args.values.direction.toUpperCase();
    if (up !== "LR" && up !== "TD") {
      throw new Error(`Unsupported --direction "${args.values.direction}". Use LR or TD.`);
    }
    dirOverride = up;
  }

  const raw = readInput(source);
  const inputFormat = detectFormat(
    source,
    raw,
    forcedFrom === "auto" ? (args.values.from ?? "auto") : forcedFrom,
  );
  const sourceLabel = source === "-" ? "stdin" : path.basename(source);

  let output: string;
  if (inputFormat === "mermaid") {
    const parsed = parseMermaidAny(raw, {
      direction: dirOverride,
      title: args.values.title,
    });
    if (parsed.family === "sequence") {
      output =
        format === "svg"
          ? renderSequenceSvg(parsed.diagram, parsed.diagram.id || "sequence", renderOpts).svg
          : renderSequenceHtml(parsed.diagram, renderOpts);
    } else if (parsed.family === "er") {
      output =
        format === "svg"
          ? renderErSvg(parsed.diagram, parsed.diagram.id || "er", renderOpts).svg
          : renderErHtml(parsed.diagram, renderOpts);
    } else if (parsed.family === "timeline") {
      output =
        format === "svg"
          ? renderTimelineSvg(parsed.diagram, parsed.diagram.id || "timeline", renderOpts).svg
          : renderTimelineHtml(parsed.diagram, renderOpts);
    } else {
      const section = parsed.section;
      if (format === "svg") {
        output = renderEditorialSvg([section], section.id, renderOpts).svg;
      } else {
        const page: EditorialPage = {
          title: section.title || "Editorial Diagram",
          eyebrow: "ELEGANCHART · MERMAID",
          subtitle: section.subtitle || "",
          metrics: [
            { label: "Nodes", value: String(section.nodes.length) },
            { label: "Edges", value: String(section.edges.length) },
            { label: "Layout", value: section.direction },
          ],
          sections: [section],
          footerLeft: `Source: ${sourceLabel}`,
          footerRight: `Profile: ${profile?.name ?? "default"}`,
        };
        output = renderEditorialHtml(page, renderOpts);
      }
    }
  } else {
    const parsed = parseJsonInput(raw);
    if (parsed.kind === "sequence") {
      const d = { ...parsed.diagram, title: args.values.title ?? parsed.diagram.title };
      output =
        format === "svg"
          ? renderSequenceSvg(d, d.id || "sequence", renderOpts).svg
          : renderSequenceHtml(d, renderOpts);
    } else if (parsed.kind === "er") {
      const d = {
        ...parsed.diagram,
        direction: dirOverride ?? parsed.diagram.direction,
        title: args.values.title ?? parsed.diagram.title,
      };
      output =
        format === "svg"
          ? renderErSvg(d, d.id || "er", renderOpts).svg
          : renderErHtml(d, renderOpts);
    } else if (parsed.kind === "timeline") {
      const d = { ...parsed.diagram, title: args.values.title ?? parsed.diagram.title };
      output =
        format === "svg"
          ? renderTimelineSvg(d, d.id || "timeline", renderOpts).svg
          : renderTimelineHtml(d, renderOpts);
    } else if (parsed.kind === "layers") {
      const d = { ...parsed.diagram, title: args.values.title ?? parsed.diagram.title };
      output =
        format === "svg"
          ? renderLayerStackSvg(d, d.id || "layers", renderOpts).svg
          : renderLayerStackHtml(d, renderOpts);
    } else if (parsed.kind === "section") {
      const section: EditorialSection = {
        ...parsed.section,
        direction: dirOverride ?? parsed.section.direction,
        title: args.values.title ?? parsed.section.title,
      };
      if (format === "svg") {
        output = renderEditorialSvg([section], section.id, renderOpts).svg;
      } else {
        const page: EditorialPage = {
          title: section.title || "Editorial Diagram",
          eyebrow: "ELEGANCHART · JSON IR",
          subtitle: section.subtitle || `${section.nodes.length} nodes · ${section.edges.length} edges`,
          metrics: [
            { label: "Nodes", value: String(section.nodes.length) },
            { label: "Edges", value: String(section.edges.length) },
            { label: "Layout", value: section.direction },
          ],
          sections: [section],
          footerLeft: `Source: ${sourceLabel}`,
          footerRight: `Profile: ${profile?.name ?? "default"}`,
        };
        output = renderEditorialHtml(page, renderOpts);
      }
    } else {
      const page: EditorialPage = {
        ...parsed.page,
        title: args.values.title ?? parsed.page.title,
        sections: parsed.page.sections.map((s) => ({
          ...s,
          direction: dirOverride ?? s.direction,
        })),
      };
      output =
        format === "svg"
          ? renderEditorialSvg(page.sections, "eleganchart", renderOpts).svg
          : renderEditorialHtml(page, renderOpts);
    }
  }

  if (args.values.out) {
    const outPath = path.resolve(args.values.out);
    fs.mkdirSync(path.dirname(outPath), { recursive: true });
    fs.writeFileSync(outPath, `${output}\n`, "utf8");
    console.error(`Wrote ${args.values.out}`);
  } else {
    process.stdout.write(`${output}\n`);
  }
  return 0;
}

async function main() {
  const argv = process.argv.slice(2);
  if (!argv.length || argv[0] === "-h" || argv[0] === "--help") {
    console.log(USAGE);
    process.exit(0);
  }
  if (argv[0] === "-v" || argv[0] === "--version") {
    console.log(VERSION);
    process.exit(0);
  }

  const [cmd, ...rest] = argv;
  if (cmd === "presets") {
    const jsonFlag = rest.includes("--json");
    if (jsonFlag) {
      console.log(
        JSON.stringify(
          {
            presets: Object.values(BUILTIN_PRESETS).map((p) => ({
              ...p,
              layout: p.layout ?? "flow",
              edgeStyle: p.edgeStyle ?? "rounded",
            })),
            profiles: Object.keys(BUILTIN_PROFILES),
            densities: ["compact", "balanced", "spacious"],
            layouts: ["flow", "bands", "columns"],
            edgeStyles: ["rounded", "sharp", "curved"],
          },
          null,
          2,
        ),
      );
    } else {
      console.log("Built-in presets (use with --preset <name>):");
      for (const p of Object.values(BUILTIN_PRESETS)) {
        const l = p.layout ?? "flow";
        const e = p.edgeStyle ?? "rounded";
        console.log(
          `  ${p.name.padEnd(13)} ${p.profile.padEnd(15)} ${p.theme.padEnd(6)} ${p.density.padEnd(9)} ${l.padEnd(8)} ${e.padEnd(8)} ${p.description}`,
        );
      }
      console.log(`\nProfiles (--profile): ${Object.keys(BUILTIN_PROFILES).join(", ")}`);
      console.log("Densities (--density): compact, balanced, spacious");
      console.log("Layouts (--layout): flow, bands, columns");
      console.log("Edge styles (--edge-style): rounded, sharp, curved");
    }
    process.exit(0);
  }
  if (cmd === "tla" || cmd === "lean") {
    process.exit(await runFormalCommand(cmd, rest));
  }
  if (cmd === "render" || cmd === "mermaid" || cmd === "json") {
    const forced = cmd === "render" ? "auto" : cmd;
    process.exit(runRenderCommand(forced, rest));
  }
  if (cmd.endsWith(".tla")) {
    process.exit(await runFormalCommand("tla", argv));
  }
  if (cmd.endsWith(".lean")) {
    process.exit(await runFormalCommand("lean", argv));
  }
  if (cmd === "-" || cmd.endsWith(".mmd") || cmd.endsWith(".mermaid") || cmd.endsWith(".json")) {
    process.exit(runRenderCommand("auto", argv));
  }

  console.error(`Unknown subcommand "${cmd}".\n\n${USAGE}`);
  process.exit(2);
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(2);
});
