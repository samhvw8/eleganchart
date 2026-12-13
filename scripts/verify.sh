#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

OUT_DIR="dev/out/verify"
BIN_PATH="./target/release/eleganchart"

declare -a CHILD_PIDS=()

cleanup() {
  local pid
  for pid in "${CHILD_PIDS[@]:-}"; do
    if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
      kill "$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
    fi
  done
  CHILD_PIDS=()
}
trap cleanup EXIT

# Single source of truth: feature | how user reaches it | what proves it works
# Format: feature|command|proof_artifact|expected_token
declare -a FEATURE_ROWS=(
  "statechart|eleganchart mermaid examples/complex/order-saga-state.mmd --preset formal --out dev/out/verify/cli-statechart.svg|dev/out/verify/cli-statechart.svg|Order Received"
  "c4|eleganchart json examples/service.json --preset c4 --out dev/out/verify/cli-c4.svg|dev/out/verify/cli-c4.svg|Webhook received"
  "graph|eleganchart mermaid examples/pipeline.mmd --out dev/out/verify/cli-graph.svg|dev/out/verify/cli-graph.svg|Receive payload"
  "mindmap|eleganchart mermaid examples/mindmap-architecture.mmd --layout organic --out dev/out/verify/cli-mindmap.svg|dev/out/verify/cli-mindmap.svg|Core Platform"
  "sequence|eleganchart mermaid examples/complex/payment-3ds-sequence.mmd --out dev/out/verify/cli-sequence.svg|dev/out/verify/cli-sequence.svg|3DS ACS"
  "er|eleganchart mermaid examples/complex/saas-billing-er.mmd --out dev/out/verify/cli-er.svg|dev/out/verify/cli-er.svg|TENANT"
  "class|eleganchart mermaid examples/shapes-class.mmd --out dev/out/verify/cli-class.svg|dev/out/verify/cli-class.svg|Renderer"
  "timeline|eleganchart mermaid examples/complex/platform-roadmap-timeline.mmd --out dev/out/verify/cli-timeline.svg|dev/out/verify/cli-timeline.svg|PHASE 1 FOUNDATION"
  "layerstack|eleganchart json examples/complex/cloud-platform-layers.json --out dev/out/verify/cli-layerstack.svg|dev/out/verify/cli-layerstack.svg|Anycast Edge"
  "formal|eleganchart json examples/service.json --preset formal --out dev/out/verify/cli-formal-render.svg|dev/out/verify/cli-formal-render.svg|Verify HMAC"
  "recommend|eleganchart recommend examples/complex/order-saga-state.mmd --json|dev/out/verify/recommend.json|candidates"
  "compare|eleganchart compare examples/complex/order-saga-state.mmd --out dev/out/verify/compare.html|dev/out/verify/compare.html|<!doctype html>"
  "wasm|import { initSync, render_mermaid_svg } from './pkg/eleganchart_wasm.js'|dev/out/verify/wasm-smoke.svg|WASM Smoke"
  "lean4-invariants|eleganchart lean formal/lean/EleganchartInvariants.lean EleganchartInvariants.eleganchart_core_invariants --tactics --out dev/out/verify/lean-proof|dev/out/verify/lean-proof/proof.svg|GOAL"
  "lean4-scaling-invariants|eleganchart lean formal/lean/EleganchartInvariants.lean EleganchartInvariants.eleganchart_scaling_invariants --tactics --out dev/out/verify/lean-scaling|dev/out/verify/lean-scaling/proof.svg|GOAL"
  "lean4-extended-invariants|eleganchart lean formal/lean/EleganchartInvariants.lean EleganchartInvariants.eleganchart_extended_invariants --tactics --out dev/out/verify/lean-extended|dev/out/verify/lean-extended/proof.svg|GOAL"
  "tla-pipeline|eleganchart tla formal/tla/RenderPipeline.tla --config formal/tla/RenderPipeline.cfg --view formal/tla/RenderPipeline.view.json --out dev/out/verify/tla-pipeline|dev/out/verify/tla-pipeline/chart.svg|ParseFatal"
  "tla-spatial-cache|eleganchart tla formal/tla/SpatialCacheCoherence.tla --config formal/tla/SpatialCacheCoherence.cfg --view formal/tla/SpatialCacheCoherence.view.json --out dev/out/verify/tla-spatial-cache|dev/out/verify/tla-spatial-cache/chart.svg|MoveRoute"
  "dot-import|eleganchart render examples/importers/service-mesh.dot --out dev/out/verify/cli-dot.svg|dev/out/verify/cli-dot.svg|Envoy Gateway"
  "d2-import|eleganchart render examples/importers/cloud-arch.d2 --out dev/out/verify/cli-d2.svg|dev/out/verify/cli-d2.svg|Global Edge CDN"
  "plantuml-import|eleganchart render examples/importers/checkout-seq.puml --out dev/out/verify/cli-puml-seq.svg|dev/out/verify/cli-puml-seq.svg|Stripe PSP"
  "excalidraw-roundtrip|eleganchart render examples/checkout.mmd --format excalidraw --out dev/out/verify/checkout.excalidraw && eleganchart render dev/out/verify/checkout.excalidraw --out dev/out/verify/cli-exc-rt.svg|dev/out/verify/cli-exc-rt.svg|Fresh referral"
  "delta|eleganchart json examples/families/payments-delta.json --out dev/out/verify/cli-delta.svg|dev/out/verify/cli-delta.svg|API Gateway"
  "swimlane|eleganchart mermaid examples/families/order-swimlane.mmd --out dev/out/verify/cli-swimlane.svg|dev/out/verify/cli-swimlane.svg|Warehouse"
  "packet|eleganchart mermaid examples/families/tcp-header-packet.mmd --out dev/out/verify/cli-packet.svg|dev/out/verify/cli-packet.svg|Source Port"
  "xychart|eleganchart mermaid examples/families/revenue-xychart.mmd --out dev/out/verify/cli-xychart.svg|dev/out/verify/cli-xychart.svg|Annual Recurring Revenue"
  "pie|eleganchart mermaid examples/families/traffic-pie.mmd --out dev/out/verify/cli-pie.svg|dev/out/verify/cli-pie.svg|Public REST API"
  "drawio-export|eleganchart render examples/checkout.mmd --format drawio --out dev/out/verify/cli-checkout.drawio|dev/out/verify/cli-checkout.drawio|<mxfile"
  "drafftink-export|eleganchart render examples/checkout.mmd --format drafftink --out dev/out/verify/cli-checkout.drafftink|dev/out/verify/cli-checkout.drafftink|\"format\": \"drafftink\""
  "ascii-export|eleganchart render examples/checkout.mmd --format ascii --out dev/out/verify/cli-checkout.txt|dev/out/verify/cli-checkout.txt|No referral"
  "png-export|eleganchart render examples/families/order-swimlane.mmd --format png --out dev/out/verify/cli-swimlane.png|dev/out/verify/cli-swimlane.png|PNG"
  "geometric-invariants|cargo test -p eleganchart-core --test invariants|dev/out/verify/geometric-invariants.log|test result: ok."
)

resolve_cargo() {
  if [[ -x "/Users/samhv/.cargo/bin/cargo" ]]; then
    echo "/Users/samhv/.cargo/bin/cargo"
    return 0
  fi
  if command -v cargo >/dev/null 2>&1; then
    command -v cargo
    return 0
  fi
  return 1
}

resolve_lean() {
  if command -v lean >/dev/null 2>&1 && lean --version >/dev/null 2>&1; then
    command -v lean
    return 0
  fi
  local candidate
  for candidate in "$HOME"/.local/share/mise/installs/http-lean/4.34.1/bin/lean \
                   "$HOME"/.local/share/mise/installs/http-lean/*/bin/lean \
                   "$HOME"/.elan/bin/lean; do
    if [[ -x "$candidate" ]] && "$candidate" --version >/dev/null 2>&1; then
      echo "$candidate"
      return 0
    fi
  done
  return 1
}

resolve_java() {
  if command -v java >/dev/null 2>&1 && java -version >/dev/null 2>&1; then
    command -v java
    return 0
  fi
  local candidate
  for candidate in "$HOME"/.local/share/mise/installs/java/*/bin/java; do
    if [[ -x "$candidate" ]] && "$candidate" -version >/dev/null 2>&1; then
      echo "$candidate"
      return 0
    fi
  done
  return 1
}

resolve_tla_runner() {
  if [[ -n "${TLA2TOOLS:-}" && -f "${TLA2TOOLS}" ]]; then
    echo "TLA2TOOLS:${TLA2TOOLS}"
    return 0
  fi
  if command -v everystate >/dev/null 2>&1 && everystate --version >/dev/null 2>&1; then
    command -v everystate
    return 0
  fi
  local candidate
  for candidate in "$HOME"/.local/share/mise/installs/github-mattzcarey-everystate/latest/everystate \
                   "$HOME"/.local/share/mise/shims/everystate; do
    if [[ -x "$candidate" ]] && "$candidate" --version >/dev/null 2>&1; then
      echo "$candidate"
      return 0
    fi
  done
  return 1
}

resolve_node() {
  if command -v node >/dev/null 2>&1 && node --version >/dev/null 2>&1; then
    command -v node
    return 0
  fi
  local candidate
  for candidate in "$HOME"/.local/share/mise/installs/node/*/bin/node; do
    if [[ -x "$candidate" ]] && "$candidate" --version >/dev/null 2>&1; then
      echo "$candidate"
      return 0
    fi
  done
  return 1
}

resolve_wasm_pack() {
  if command -v wasm-pack >/dev/null 2>&1 && wasm-pack --version >/dev/null 2>&1; then
    command -v wasm-pack
    return 0
  fi
  local candidate
  for candidate in "$HOME"/.local/share/mise/installs/cargo-wasm-pack/*/bin/wasm-pack; do
    if [[ -x "$candidate" ]] && "$candidate" --version >/dev/null 2>&1; then
      echo "$candidate"
      return 0
    fi
  done
  return 1
}

resolve_okf() {
  if command -v okf >/dev/null 2>&1 && okf --version >/dev/null 2>&1; then
    command -v okf
    return 0
  fi
  local candidate="$HOME/.local/share/mise/installs/github-samhvw8-okf/latest/okf"
  if [[ -x "$candidate" ]] && "$candidate" --version >/dev/null 2>&1; then
    echo "$candidate"
    return 0
  fi
  return 1
}

cmd_list() {
  printf '%-22s | %-88s | %s\n' "feature" "how user reaches it" "what proves it works"
  printf '%-22s-+-%-88s-+-%s\n' "----------------------" "----------------------------------------------------------------------------------------" "-----------------------------------------"
  local row feature cmd artifact token
  for row in "${FEATURE_ROWS[@]}"; do
    IFS='|' read -r feature cmd artifact token <<< "$row"
    printf '%-22s | %-88s | %s (contains %s)\n' "$feature" "$cmd" "$artifact" "$token"
  done
}

cmd_doctor() {
  local failures=0
  local cargo_bin lean_bin java_bin tla_bin node_bin wasm_pack_bin okf_bin

  echo "==> Running read-only preflight (--doctor)"

  if cargo_bin="$(resolve_cargo)"; then
    echo "  [OK] cargo: $cargo_bin ($("$cargo_bin" --version))"
  else
    echo "  [FAIL] cargo not found. Fix: install Rustup or add /Users/samhv/.cargo/bin to PATH" >&2
    failures=$((failures + 1))
  fi

  if lean_bin="$(resolve_lean)"; then
    echo "  [OK] lean: $lean_bin ($("$lean_bin" --version))"
  else
    echo "  [FAIL] lean v4.34.1 not found. Fix: mise use -g http:lean@4.34.1" >&2
    failures=$((failures + 1))
  fi

  if java_bin="$(resolve_java)"; then
    echo "  [OK] java: $java_bin"
  else
    echo "  [FAIL] java not found (required for TLC / everystate). Fix: mise use -g java@temurin-21" >&2
    failures=$((failures + 1))
  fi

  if tla_bin="$(resolve_tla_runner)"; then
    echo "  [OK] tla runner: $tla_bin"
  else
    echo "  [FAIL] everystate / TLA2TOOLS not found. Fix: mise use -g github:mattzcarey/everystate" >&2
    failures=$((failures + 1))
  fi

  if node_bin="$(resolve_node)"; then
    echo "  [OK] node: $node_bin ($("$node_bin" --version))"
  else
    echo "  [FAIL] node not found. Fix: mise use -g node@22" >&2
    failures=$((failures + 1))
  fi

  if wasm_pack_bin="$(resolve_wasm_pack)"; then
    echo "  [OK] wasm-pack: $wasm_pack_bin ($("$wasm_pack_bin" --version))"
  else
    echo "  [FAIL] wasm-pack not found. Fix: mise use -g cargo:wasm-pack" >&2
    failures=$((failures + 1))
  fi

  if [[ -x "$BIN_PATH" ]]; then
    echo "  [OK] release binary: $BIN_PATH ($("$BIN_PATH" --version))"
  else
    echo "  [FAIL] release binary missing at $BIN_PATH. Fix: /Users/samhv/.cargo/bin/cargo build --release --workspace" >&2
    failures=$((failures + 1))
  fi

  if [[ -f "pkg/eleganchart_wasm.js" && -f "pkg/eleganchart_wasm_bg.wasm" ]]; then
    echo "  [OK] wasm package: pkg/eleganchart_wasm.js + pkg/eleganchart_wasm_bg.wasm"
  else
    echo "  [FAIL] WASM pkg/ missing. Fix: wasm-pack build crates/eleganchart-wasm --target web --out-dir ../../pkg --release" >&2
    failures=$((failures + 1))
  fi

  if [[ -d ".okf" ]]; then
    if okf_bin="$(resolve_okf)"; then
      echo "  [OK] okf: $okf_bin ($("$okf_bin" --version))"
    else
      echo "  [FAIL] .okf bundle exists but okf CLI not found. Fix: mise use -g github:samhvw8/okf" >&2
      failures=$((failures + 1))
    fi
  fi

  if [[ "$failures" -gt 0 ]]; then
    echo "Preflight failed with $failures missing prerequisite(s)." >&2
    return 1
  fi
  echo "All preflight checks passed."
}

run_static_checks() {
  local cargo_bin okf_bin
  cargo_bin="$(resolve_cargo)"

  echo "==> Running static checks"
  bash -n scripts/verify.sh
  echo "  [OK] bash -n scripts/verify.sh"

  local sc_bin=""
  if command -v shellcheck >/dev/null 2>&1 && shellcheck --version >/dev/null 2>&1; then
    sc_bin="$(command -v shellcheck)"
  else
    local candidate
    for candidate in "$HOME"/.local/share/mise/installs/shellcheck/latest/shellcheck-v*/shellcheck; do
      if [[ -x "$candidate" ]]; then
        sc_bin="$candidate"
        break
      fi
    done
  fi
  if [[ -n "$sc_bin" ]]; then
    "$sc_bin" scripts/verify.sh
    echo "  [OK] shellcheck scripts/verify.sh"
  fi

  "$cargo_bin" check -p eleganchart-core -p eleganchart-wasm --target wasm32-unknown-unknown
  echo "  [OK] wasm32-unknown-unknown target check"

  if [[ -d ".okf" ]]; then
    okf_bin="$(resolve_okf)"
    "$okf_bin" validate .okf --strict
    echo "  [OK] okf validate .okf --strict"
  fi
}

assert_svg_artifact() {
  local path="$1"
  local expected="$2"
  local node_bin="$3"
  [[ -s "$path" ]] || { echo "Missing or empty SVG artifact: $path" >&2; return 1; }
  "$node_bin" -e '
    const fs = require("fs");
    const [file, token] = process.argv.slice(1);
    const text = fs.readFileSync(file, "utf8");
    if (!text.includes("<svg") || !text.includes("</svg>")) {
      console.error("Invalid SVG wrapper in " + file);
      process.exit(1);
    }
    if (text.includes("NaN") || text.includes("Infinity")) {
      console.error("Found NaN/Infinity in " + file);
      process.exit(1);
    }
    if (token && !text.includes(token)) {
      console.error("Expected token \"" + token + "\" not found in " + file);
      process.exit(1);
    }
  ' "$path" "$expected"
}

assert_html_artifact() {
  local path="$1"
  local expected="$2"
  local node_bin="$3"
  [[ -s "$path" ]] || { echo "Missing or empty HTML artifact: $path" >&2; return 1; }
  "$node_bin" -e '
    const fs = require("fs");
    const [file, token] = process.argv.slice(1);
    const text = fs.readFileSync(file, "utf8");
    if (!text.toLowerCase().includes("<!doctype html>")) {
      console.error("Missing <!doctype html> in " + file);
      process.exit(1);
    }
    if (!text.includes("<svg") || !text.includes("</svg>")) {
      console.error("Missing embedded SVG in " + file);
      process.exit(1);
    }
    if (text.includes("NaN") || text.includes("Infinity")) {
      console.error("Found NaN/Infinity in " + file);
      process.exit(1);
    }
    if (token && !text.includes(token)) {
      console.error("Expected token \"" + token + "\" not found in " + file);
      process.exit(1);
    }
  ' "$path" "$expected"
}

assert_json_artifact() {
  local path="$1"
  local expected="$2"
  local node_bin="$3"
  [[ -s "$path" ]] || { echo "Missing or empty JSON artifact: $path" >&2; return 1; }
  "$node_bin" -e '
    const fs = require("fs");
    const [file, token] = process.argv.slice(1);
    const text = fs.readFileSync(file, "utf8");
    JSON.parse(text);
    if (token && !text.includes(token)) {
      console.error("Expected token \"" + token + "\" not found in " + file);
      process.exit(1);
    }
  ' "$path" "$expected"
}

assert_drawio_artifact() {
  local path="$1"
  local expected="$2"
  local node_bin="$3"
  [[ -s "$path" ]] || { echo "Missing or empty drawio artifact: $path" >&2; return 1; }
  "$node_bin" -e '
    const fs = require("fs");
    const [file, token] = process.argv.slice(1);
    const text = fs.readFileSync(file, "utf8");
    if (!text.includes("<mxfile") || !text.includes("<mxGraphModel") || !text.includes("</mxfile>")) {
      console.error("Invalid Draw.io XML in " + file);
      process.exit(1);
    }
    if (text.includes("var(--")) {
      console.error("Unresolved CSS var in " + file);
      process.exit(1);
    }
    if (token && !text.includes(token)) {
      console.error("Expected token \"" + token + "\" not found in " + file);
      process.exit(1);
    }
  ' "$path" "$expected"
}

assert_png_artifact() {
  local path="$1"
  local node_bin="$2"
  [[ -s "$path" ]] || { echo "Missing or empty PNG artifact: $path" >&2; return 1; }
  "$node_bin" -e '
    const fs = require("fs");
    const buf = fs.readFileSync(process.argv[1]);
    const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
    if (buf.length < 1000 || !buf.subarray(0, 8).equals(sig)) {
      console.error("Invalid PNG signature or size in " + process.argv[1] + " (" + buf.length + "B)");
      process.exit(1);
    }
  ' "$path"
}

verify_artifacts_post_teardown() {
  local node_bin="$1"
  echo "==> Running post-teardown proof artifact assertions"
  local row feature cmd artifact token
  for row in "${FEATURE_ROWS[@]}"; do
    IFS='|' read -r feature cmd artifact token <<< "$row"
    case "$artifact" in
      *.svg)
        assert_svg_artifact "$artifact" "$token" "$node_bin"
        ;;
      *.html)
        assert_html_artifact "$artifact" "$token" "$node_bin"
        ;;
      *.json)
        assert_json_artifact "$artifact" "$token" "$node_bin"
        ;;
      *.drawio)
        assert_drawio_artifact "$artifact" "$token" "$node_bin"
        ;;
      *.png)
        assert_png_artifact "$artifact" "$node_bin"
        ;;
      *)
        [[ -s "$artifact" ]] || { echo "Missing or empty artifact: $artifact" >&2; return 1; }
        grep -qF "$token" "$artifact" || { echo "Expected token '$token' missing in $artifact" >&2; return 1; }
        ;;
    esac
    echo "  [OK] $feature -> $artifact"
  done

  assert_html_artifact "$OUT_DIR/lean-proof/proof.html" "eleganchart_core_invariants" "$node_bin"
  assert_svg_artifact "$OUT_DIR/lean-proof/lemmas.svg" "chain_all_suffix_disjoint" "$node_bin"
  assert_html_artifact "$OUT_DIR/lean-scaling/proof.html" "eleganchart_scaling_invariants" "$node_bin"
  assert_html_artifact "$OUT_DIR/lean-extended/proof.html" "eleganchart_extended_invariants" "$node_bin"
  assert_html_artifact "$OUT_DIR/tla-pipeline/chart.html" "RenderPipeline" "$node_bin"
  assert_html_artifact "$OUT_DIR/tla-spatial-cache/chart.html" "SpatialCacheCoherence" "$node_bin"
  assert_json_artifact "$OUT_DIR/wasm-check.json" "render_diagram" "$node_bin"
  echo "  [OK] supplementary formal & WASM artifacts verified"
}

cmd_verify() {
  cmd_doctor
  run_static_checks

  local cargo_bin lean_bin node_bin
  cargo_bin="$(resolve_cargo)"
  lean_bin="$(resolve_lean)"
  node_bin="$(resolve_node)"

  rm -rf "$OUT_DIR"
  mkdir -p "$OUT_DIR"

  echo "==> Running CLI family E2E journeys"
  "$BIN_PATH" mermaid examples/complex/order-saga-state.mmd --preset formal --out "$OUT_DIR/cli-statechart.svg"
  "$BIN_PATH" json examples/service.json --preset c4 --out "$OUT_DIR/cli-c4.svg"
  "$BIN_PATH" mermaid examples/pipeline.mmd --out "$OUT_DIR/cli-graph.svg"
  "$BIN_PATH" mermaid examples/mindmap-architecture.mmd --layout organic --out "$OUT_DIR/cli-mindmap.svg"
  "$BIN_PATH" mermaid examples/complex/payment-3ds-sequence.mmd --out "$OUT_DIR/cli-sequence.svg"
  "$BIN_PATH" mermaid examples/complex/saas-billing-er.mmd --out "$OUT_DIR/cli-er.svg"
  "$BIN_PATH" mermaid examples/shapes-class.mmd --out "$OUT_DIR/cli-class.svg"
  "$BIN_PATH" mermaid examples/complex/platform-roadmap-timeline.mmd --out "$OUT_DIR/cli-timeline.svg"
  "$BIN_PATH" json examples/complex/cloud-platform-layers.json --out "$OUT_DIR/cli-layerstack.svg"
  "$BIN_PATH" json examples/service.json --preset formal --out "$OUT_DIR/cli-formal-render.svg"

  echo "==> Running Direction A (importers), Direction B (new families), and Direction C (outputs)"
  "$BIN_PATH" render examples/importers/service-mesh.dot --out "$OUT_DIR/cli-dot.svg"
  "$BIN_PATH" render examples/importers/cloud-arch.d2 --out "$OUT_DIR/cli-d2.svg"
  "$BIN_PATH" render examples/importers/checkout-seq.puml --out "$OUT_DIR/cli-puml-seq.svg"
  "$BIN_PATH" render examples/importers/domain-class.puml --out "$OUT_DIR/cli-puml-class.svg"
  "$BIN_PATH" render examples/checkout.mmd --format excalidraw --out "$OUT_DIR/checkout.excalidraw"
  "$BIN_PATH" render "$OUT_DIR/checkout.excalidraw" --out "$OUT_DIR/cli-exc-rt.svg"
  "$BIN_PATH" json examples/families/payments-delta.json --out "$OUT_DIR/cli-delta.svg"
  "$BIN_PATH" mermaid examples/families/order-swimlane.mmd --out "$OUT_DIR/cli-swimlane.svg"
  "$BIN_PATH" mermaid examples/families/tcp-header-packet.mmd --out "$OUT_DIR/cli-packet.svg"
  "$BIN_PATH" mermaid examples/families/revenue-xychart.mmd --out "$OUT_DIR/cli-xychart.svg"
  "$BIN_PATH" mermaid examples/families/traffic-pie.mmd --out "$OUT_DIR/cli-pie.svg"
  "$BIN_PATH" render examples/checkout.mmd --format drawio --out "$OUT_DIR/cli-checkout.drawio"
  "$BIN_PATH" render examples/checkout.mmd --format drafftink --out "$OUT_DIR/cli-checkout.drafftink"
  "$BIN_PATH" render examples/checkout.mmd --format ascii --out "$OUT_DIR/cli-checkout.txt"
  "$BIN_PATH" render examples/families/order-swimlane.mmd --format png --out "$OUT_DIR/cli-swimlane.png"

  echo "==> Running recommend & compare journeys"
  "$BIN_PATH" recommend examples/complex/order-saga-state.mmd --json > "$OUT_DIR/recommend.json"
  "$BIN_PATH" compare examples/complex/order-saga-state.mmd --out "$OUT_DIR/compare.html"

  echo "==> Running Lean 4 formal invariants check"
  local lean_log="$OUT_DIR/lean-direct.log"
  "$lean_bin" formal/lean/EleganchartInvariants.lean > "$lean_log"
  cat "$lean_log"
  if grep -qiE 'sorryAx|declaration uses .sorry.' "$lean_log"; then
    echo "Lean proof uses sorry!" >&2
    return 1
  fi
  local axiom_count
  axiom_count="$(grep -c "does not depend on any axioms" "$lean_log" || true)"
  if [[ "$axiom_count" -lt 13 ]]; then
    echo "Expected 13 axiom-free #print axioms checks, got $axiom_count" >&2
    return 1
  fi
  "$BIN_PATH" lean formal/lean/EleganchartInvariants.lean EleganchartInvariants.eleganchart_core_invariants --tactics --out "$OUT_DIR/lean-proof"
  "$BIN_PATH" lean formal/lean/EleganchartInvariants.lean EleganchartInvariants.eleganchart_scaling_invariants --tactics --out "$OUT_DIR/lean-scaling"
  "$BIN_PATH" lean formal/lean/EleganchartInvariants.lean EleganchartInvariants.eleganchart_extended_invariants --tactics --out "$OUT_DIR/lean-extended"

  echo "==> Running TLA+ RenderPipeline & SpatialCacheCoherence formal checks"
  "$BIN_PATH" tla formal/tla/RenderPipeline.tla \
    --config formal/tla/RenderPipeline.cfg \
    --view formal/tla/RenderPipeline.view.json \
    --out "$OUT_DIR/tla-pipeline"
  "$BIN_PATH" tla formal/tla/SpatialCacheCoherence.tla \
    --config formal/tla/SpatialCacheCoherence.cfg \
    --view formal/tla/SpatialCacheCoherence.view.json \
    --out "$OUT_DIR/tla-spatial-cache"

  echo "==> Running WASM bundle / API smoke check via Node ESM"
  "$node_bin" --input-type=module -e '
    import fs from "node:fs";
    import path from "node:path";
    import {
      initSync,
      list_presets_json,
      render_mermaid_svg,
      render_json_svg,
      recommend_mermaid_json,
      render_compare_mermaid_html,
      render_mermaid_drafftink,
      render_diagram,
    } from "./pkg/eleganchart_wasm.js";

    const wasmBytes = fs.readFileSync(path.resolve("./pkg/eleganchart_wasm_bg.wasm"));
    initSync({ module: wasmBytes });

    const presets = JSON.parse(list_presets_json());
    if (!Array.isArray(presets.presets) || presets.presets.length === 0) {
      throw new Error("list_presets_json returned empty presets");
    }

    const mermaidInput = "flowchart LR\n  A[WASM Smoke] --> B[Verified SVG]";
    const mermaidSvg = render_mermaid_svg(mermaidInput, "{}");
    if (!mermaidSvg.includes("<svg") || !mermaidSvg.includes("WASM Smoke")) {
      throw new Error("render_mermaid_svg failed smoke check");
    }
    fs.writeFileSync("dev/out/verify/wasm-smoke.svg", mermaidSvg);

    const jsonInput = fs.readFileSync("examples/arch-layers.json", "utf8");
    const jsonSvg = render_json_svg(jsonInput, "{}");
    if (!jsonSvg.includes("<svg")) {
      throw new Error("render_json_svg failed smoke check");
    }

    const rec = JSON.parse(recommend_mermaid_json(mermaidInput, "report"));
    if (!Array.isArray(rec.candidates) || rec.candidates.length === 0) {
      throw new Error("recommend_mermaid_json returned empty candidates");
    }

    const cmpHtml = render_compare_mermaid_html(mermaidInput, "report");
    if (!cmpHtml.toLowerCase().includes("<!doctype html>")) {
      throw new Error("render_compare_mermaid_html failed smoke check");
    }

    const d2Drawio = render_diagram("a -> b: hello", "d2", "drawio", "{}");
    if (!d2Drawio.includes("<mxfile")) {
      throw new Error("render_diagram(d2, drawio) failed smoke check");
    }
    const d2Drafftink = JSON.parse(render_diagram("a -> b: hello", "d2", "drafftink", "{}"));
    if (d2Drafftink.format !== "drafftink" || d2Drafftink.version !== 1 || !Array.isArray(d2Drafftink.elements) || d2Drafftink.elements.length === 0) {
      throw new Error("render_diagram(d2, drafftink) failed smoke check");
    }
    const mmdDrafftink = JSON.parse(render_mermaid_drafftink(mermaidInput, "{}"));
    if (mmdDrafftink.format !== "drafftink" || !Array.isArray(mmdDrafftink.elements) || mmdDrafftink.elements.length === 0) {
      throw new Error("render_mermaid_drafftink failed smoke check");
    }
    const dotAscii = render_diagram("digraph G { A -> B; }", "dot", "ascii", "{}");
    if (!dotAscii.includes("A") || !dotAscii.includes("B")) {
      throw new Error("render_diagram(dot, ascii) failed smoke check");
    }

    fs.writeFileSync("dev/out/verify/wasm-check.json", JSON.stringify({
      ok: true,
      apis: [
        "list_presets_json",
        "render_mermaid_svg",
        "render_json_svg",
        "recommend_mermaid_json",
        "render_compare_mermaid_html",
        "render_diagram"
      ],
      presetsCount: presets.presets.length,
      candidateCount: rec.candidates.length,
      svgBytes: mermaidSvg.length,
      jsonSvgBytes: jsonSvg.length,
      compareHtmlBytes: cmpHtml.length
    }, null, 2));
  '

  echo "==> Running geometric & 40-seeded property invariants"
  "$cargo_bin" test -p eleganchart-core --test invariants | tee "$OUT_DIR/geometric-invariants.log"

  cleanup
  verify_artifacts_post_teardown "$node_bin"
  echo "VERIFY PASSED: all journeys, formal proofs, WASM checks, and geometric invariants succeeded."
}

cmd_fuzz() {
  cmd_doctor
  local cargo_bin node_bin fuzz_dir
  cargo_bin="$(resolve_cargo)"
  node_bin="$(resolve_node)"
  fuzz_dir="$OUT_DIR/fuzz"

  mkdir -p "$fuzz_dir"

  echo "==> Running full workspace test suite (including 40 seeded property fuzz graphs)"
  "$cargo_bin" test --workspace

  echo "==> Generating and fuzz-driving randomized Mermaid & JSON diagrams through CLI"
  # shellcheck disable=SC2016
  "$node_bin" -e '
    const fs = require("fs");
    const path = require("path");
    const { execFileSync } = require("child_process");

    const fuzzDir = path.resolve("dev/out/verify/fuzz");
    const bin = path.resolve("./target/release/eleganchart");

    // Deterministic PRNG (Mulberry32) for reproducible fuzz runs
    let seed = 0x51a7e2026 >>> 0;
    function rand() {
      seed += 0x6D2B79F5;
      let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
      t ^= t + Math.imul(t ^ (t >>> 7), 61 | t);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    }
    function pick(arr) { return arr[Math.floor(rand() * arr.length)]; }

    const layouts = ["flow", "bands", "columns", "atlas"];
    const edges = ["rounded", "sharp", "curved"];
    const themes = ["light", "dark"];
    const densities = ["compact", "balanced", "spacious"];

    let casesRun = 0;

    // 10 randomized flowcharts
    for (let c = 0; c < 10; c++) {
      const nNodes = 4 + Math.floor(rand() * 8);
      const lines = [`flowchart ${rand() < 0.5 ? "LR" : "TD"}`];
      for (let i = 0; i < nNodes; i++) {
        lines.push(`  n${i}[Node ${i}]`);
      }
      for (let i = 0; i < nNodes - 1; i++) {
        lines.push(`  n${i} --> n${i + 1}`);
        if (rand() < 0.45 && i + 2 < nNodes) {
          lines.push(`  n${i} -->|skip| n${i + 2}`);
        }
      }
      const inFile = path.join(fuzzDir, `fuzz-flow-${c}.mmd`);
      const outFile = path.join(fuzzDir, `fuzz-flow-${c}.svg`);
      fs.writeFileSync(inFile, lines.join("\n"));
      execFileSync(bin, [
        "render", inFile,
        "--layout", pick(layouts),
        "--edge-style", pick(edges),
        "--theme", pick(themes),
        "--density", pick(densities),
        "--out", outFile
      ]);
      const svg = fs.readFileSync(outFile, "utf8");
      if (!svg.includes("<svg") || !svg.includes("</svg>") || svg.includes("NaN") || svg.includes("Infinity")) {
        throw new Error(`Fuzz failure on ${inFile}`);
      }
      casesRun++;
    }

    // 6 randomized stateDiagram-v2 charts
    for (let c = 0; c < 6; c++) {
      const nStates = 3 + Math.floor(rand() * 6);
      const lines = ["stateDiagram-v2", "  direction LR", "  [*] --> s0"];
      for (let i = 0; i < nStates; i++) {
        lines.push(`  state "State ${i}" as s${i}`);
      }
      for (let i = 0; i < nStates - 1; i++) {
        lines.push(`  s${i} --> s${i + 1}: step_${i}`);
        if (rand() < 0.35 && i > 0) {
          lines.push(`  s${i} --> s${i - 1}: retry`);
        }
      }
      lines.push(`  s${nStates - 1} --> [*]`);
      const inFile = path.join(fuzzDir, `fuzz-state-${c}.mmd`);
      const outFile = path.join(fuzzDir, `fuzz-state-${c}.svg`);
      fs.writeFileSync(inFile, lines.join("\n"));
      execFileSync(bin, ["mermaid", inFile, "--preset", "formal", "--out", outFile]);
      const svg = fs.readFileSync(outFile, "utf8");
      if (!svg.includes("<svg") || !svg.includes("</svg>") || svg.includes("NaN") || svg.includes("Infinity")) {
        throw new Error(`Fuzz failure on ${inFile}`);
      }
      casesRun++;
    }

    // 4 randomized JSON section diagrams
    for (let c = 0; c < 4; c++) {
      const nNodes = 3 + Math.floor(rand() * 5);
      const nodes = [];
      const edgeList = [];
      for (let i = 0; i < nNodes; i++) {
        nodes.push({ id: `k${i}`, title: `Svc ${i}`, kind: i === 0 ? "entry" : "service" });
      }
      for (let i = 0; i < nNodes - 1; i++) {
        edgeList.push({ from: `k${i}`, to: `k${i + 1}`, label: `rpc_${i}` });
      }
      const doc = {
        id: `fuzz-json-${c}`,
        title: `Fuzz JSON ${c}`,
        direction: rand() < 0.5 ? "LR" : "TD",
        nodes,
        edges: edgeList
      };
      const inFile = path.join(fuzzDir, `fuzz-json-${c}.json`);
      const outFile = path.join(fuzzDir, `fuzz-json-${c}.svg`);
      fs.writeFileSync(inFile, JSON.stringify(doc, null, 2));
      execFileSync(bin, ["json", inFile, "--out", outFile]);
      const svg = fs.readFileSync(outFile, "utf8");
      if (!svg.includes("<svg") || !svg.includes("</svg>") || svg.includes("NaN") || svg.includes("Infinity")) {
        throw new Error(`Fuzz failure on ${inFile}`);
      }
      casesRun++;
    }

    console.log(`Fuzz CLI passed ${casesRun} randomized Mermaid/JSON cases cleanly.`);
  '
}

case "${1:-}" in
  --list)
    cmd_list
    ;;
  --doctor)
    cmd_doctor
    ;;
  --fuzz)
    cmd_fuzz
    ;;
  "")
    cmd_verify
    ;;
  -h|--help)
    echo "Usage: bash scripts/verify.sh [--list | --doctor | --fuzz]"
    ;;
  *)
    echo "Unknown flag: $1" >&2
    echo "Usage: bash scripts/verify.sh [--list | --doctor | --fuzz]" >&2
    exit 1
    ;;
esac
