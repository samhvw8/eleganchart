#!/usr/bin/env node
import fs from "node:fs/promises";
import path from "node:path";
import { listPresets, render } from "./index.mjs";

function usage() {
  console.log(`eleganchart (Node/WASM CLI)

Usage:
  eleganchart render <file|-> [options]
  eleganchart mermaid <file|-> [options]
  eleganchart json <file|-> [options]
  eleganchart presets [--json]

Formats:
  --from <auto|mermaid|json|dot|d2|puml|excalidraw>
  --format <svg|html|excalidraw|drafftink|drawio|text|ascii>
  Families (29): flowchart, stateDiagram-v2, patternmap, mindmap, sequenceDiagram,
    erDiagram, classDiagram, timeline, layers, gantt, sankey-beta, quadrantChart,
    gitGraph, deltaDiagram (%% diff:), swimlane, packet-beta, xychart-beta, pie,
    wardleyMap, eventModel, deployment, pert, serviceBlueprint, fishbone,
    traceability, securityMatrix, kanban, flywheel/loop, waterfall, radarChart,
    heatmap, unitGrid, treemap, funnel/pyramid

Options:
  --preset <name>
  --layout <auto|flow|bands|columns|atlas|organic>
  --edge-style <rounded|sharp|curved>
  --motion <off|hover|flow>
  --density <compact|balanced|spacious>
  --theme <auto|light|dark>
  --target <auto|report|slides|doc|print|wide|dark>
  --profile <name>
  --out <file>
  -h, --help`);
}

async function readStdin() {
  const chunks = [];
  for await (const chunk of process.stdin) {
    chunks.push(chunk);
  }
  return Buffer.concat(chunks).toString("utf8");
}

async function main() {
  const argv = process.argv.slice(2);
  if (argv.length === 0 || argv.includes("-h") || argv.includes("--help")) {
    usage();
    return;
  }

  let cmd = argv[0];
  let idx = 1;
  if (cmd === "presets") {
    const catalog = await listPresets();
    console.log(JSON.stringify(catalog, null, 2));
    return;
  }

  let inputArg = cmd;
  if (cmd === "render" || cmd === "mermaid" || cmd === "json") {
    inputArg = argv[1];
    idx = 2;
  }
  if (!inputArg) {
    throw new Error("Missing input file path (or '-' for stdin)");
  }

  const options = {};
  if (cmd === "mermaid") options.from = "mermaid";
  if (cmd === "json") options.from = "json";
  let outFile = null;

  while (idx < argv.length) {
    const flag = argv[idx];
    const val = argv[idx + 1];
    const requireVal = () => {
      if (val === undefined) throw new Error(`Missing value for ${flag}`);
      idx += 2;
      return val;
    };
    switch (flag) {
      case "--from":
        options.from = requireVal();
        break;
      case "--format":
        options.format = requireVal();
        break;
      case "--preset":
        options.preset = requireVal();
        break;
      case "--layout":
        options.layout = requireVal();
        break;
      case "--edge-style":
        options.edgeStyle = requireVal();
        break;
      case "--motion":
        options.motion = requireVal();
        break;
      case "--density":
        options.density = requireVal();
        break;
      case "--theme":
        options.theme = requireVal();
        break;
      case "--target":
        options.target = requireVal();
        break;
      case "--profile":
        options.profile = requireVal();
        break;
      case "--out":
        outFile = requireVal();
        break;
      default:
        throw new Error(`Unknown option: ${flag}`);
    }
  }

  const input = inputArg === "-" ? await readStdin() : await fs.readFile(inputArg, "utf8");
  const result = await render(input, options);
  if (outFile) {
    await fs.mkdir(path.dirname(path.resolve(outFile)), { recursive: true });
    await fs.writeFile(outFile, result, "utf8");
  } else {
    process.stdout.write(result);
  }
}

main().catch((err) => {
  console.error(err?.message || String(err));
  process.exit(1);
});
