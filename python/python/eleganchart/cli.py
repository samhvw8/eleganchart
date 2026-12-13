from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys
from typing import List, Optional

from . import list_presets, render


def main(argv: Optional[List[str]] = None) -> int:
    parser = argparse.ArgumentParser(prog="eleganchart", description="Render editorial diagrams with eleganchart")
    sub = parser.add_subparsers(dest="command", required=True)

    render_p = sub.add_parser("render", help="Render a diagram file or '-' for stdin")
    render_p.add_argument("input", help="Path to input file or '-'")
    render_p.add_argument("--from", dest="from_fmt", default="auto")
    render_p.add_argument("--format", dest="output_format", default="svg")
    render_p.add_argument("--preset", default=None)
    render_p.add_argument("--layout", default=None)
    render_p.add_argument("--edge-style", default=None)
    render_p.add_argument("--density", default=None)
    render_p.add_argument("--motion", default=None)
    render_p.add_argument("--theme", default=None)
    render_p.add_argument("--target", default=None)
    render_p.add_argument("--profile", default=None)
    render_p.add_argument("--out", default=None)

    sub.add_parser("presets", help="Print preset catalog JSON")

    args = parser.parse_args(argv)
    if args.command == "presets":
        print(json.dumps(list_presets(), indent=2))
        return 0

    src = sys.stdin.read() if args.input == "-" else Path(args.input).read_text(encoding="utf-8")
    out = render(
        src,
        from_fmt=args.from_fmt,
        output_format=args.output_format,
        preset=args.preset,
        layout=args.layout,
        edge_style=args.edge_style,
        density=args.density,
        motion=args.motion,
        theme=args.theme,
        target=args.target,
        profile=args.profile,
    )
    if args.out:
        out_path = Path(args.out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(out, encoding="utf-8")
    else:
        sys.stdout.write(out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
