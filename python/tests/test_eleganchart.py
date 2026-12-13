import json
import subprocess
import sys

import eleganchart


def test_render_svg_and_html():
    mmd = "flowchart LR\n  A[Client] --> B[API]\n  B --> C[(Postgres)]\n"
    svg = eleganchart.render_svg(mmd, preset="c4", layout="flow", edge_style="rounded")
    assert "<svg" in svg and "Client" in svg and "API" in svg

    html = eleganchart.render_html(mmd, motion="hover")
    assert html.startswith("<!doctype html>") and "<svg" in html


def test_render_resilient_recovers_and_reports_diagnostics():
    partial = eleganchart.render_resilient("flowchart LR\n  A[Start] --> B[End]\n  B -->")
    assert not partial.ok
    assert partial.recovered
    assert partial.output and "<svg" in partial.output
    assert len(partial.diagnostics) == 1
    assert partial.diagnostics[0].line == 3

    broken = eleganchart.render_resilient('{\n  "title": "Bad",\n  "nodes": [1,\n', from_fmt="json")
    assert not broken.ok
    assert not broken.recovered
    assert broken.output is None
    assert broken.diagnostics and broken.diagnostics[0].line is not None


def test_presets_and_recommend():
    catalog = eleganchart.list_presets()
    assert catalog["presets"]
    rec = eleganchart.recommend("flowchart LR\n  A --> B\n")
    assert rec["candidates"]


def test_python_cli_invocation(tmp_path):
    in_file = tmp_path / "sample.mmd"
    out_file = tmp_path / "out.svg"
    in_file.write_text("flowchart LR\n  A[One] --> B[Two]\n", encoding="utf-8")
    subprocess.run(
        [sys.executable, "-m", "eleganchart.cli", "render", str(in_file), "--out", str(out_file)],
        check=True,
    )
    svg = out_file.read_text(encoding="utf-8")
    assert "<svg" in svg and "One" in svg and "Two" in svg

    p = subprocess.run(
        [sys.executable, "-m", "eleganchart.cli", "presets"],
        check=True,
        capture_output=True,
        text=True,
    )
    assert "presets" in json.loads(p.stdout)
