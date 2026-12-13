from __future__ import annotations

from dataclasses import dataclass
import json
from typing import Any, Dict, List, Optional

from . import _eleganchart


@dataclass(frozen=True)
class Diagnostic:
    line: Optional[int]
    column: Optional[int]
    severity: str
    message: str
    snippet: Optional[str] = None


@dataclass(frozen=True)
class ResilientRenderResult:
    ok: bool
    recovered: bool
    family: Optional[str]
    title: Optional[str]
    output: Optional[str]
    diagnostics: List[Diagnostic]


def _serialize_options(
    *,
    preset: Optional[str] = None,
    layout: Optional[str] = None,
    edge_style: Optional[str] = None,
    density: Optional[str] = None,
    motion: Optional[str] = None,
    theme: Optional[str] = None,
    target: Optional[str] = None,
    profile: Optional[Any] = None,
) -> str:
    payload: Dict[str, Any] = {}
    if preset is not None:
        payload["preset"] = preset
    if layout is not None:
        payload["layout"] = layout
    if edge_style is not None:
        payload["edgeStyle"] = edge_style
    if density is not None:
        payload["density"] = density
    if motion is not None:
        payload["motion"] = motion
    if theme is not None:
        payload["theme"] = theme
    if target is not None:
        payload["target"] = target
    if profile is not None:
        payload["profile"] = profile
    return json.dumps(payload)


def render(
    text: str,
    *,
    from_fmt: str = "auto",
    output_format: str = "svg",
    preset: Optional[str] = None,
    layout: Optional[str] = None,
    edge_style: Optional[str] = None,
    density: Optional[str] = None,
    motion: Optional[str] = None,
    theme: Optional[str] = None,
    target: Optional[str] = None,
    profile: Optional[Any] = None,
) -> str:
    opts = _serialize_options(
        preset=preset,
        layout=layout,
        edge_style=edge_style,
        density=density,
        motion=motion,
        theme=theme,
        target=target,
        profile=profile,
    )
    return _eleganchart.render_diagram(text, from_fmt, output_format, opts)


def render_svg(text: str, **kwargs: Any) -> str:
    kwargs["output_format"] = "svg"
    return render(text, **kwargs)


def render_html(text: str, **kwargs: Any) -> str:
    kwargs["output_format"] = "html"
    return render(text, **kwargs)


def render_resilient(
    text: str,
    *,
    from_fmt: str = "auto",
    output_format: str = "svg",
    preset: Optional[str] = None,
    layout: Optional[str] = None,
    edge_style: Optional[str] = None,
    density: Optional[str] = None,
    motion: Optional[str] = None,
    theme: Optional[str] = None,
    target: Optional[str] = None,
    profile: Optional[Any] = None,
) -> ResilientRenderResult:
    opts = _serialize_options(
        preset=preset,
        layout=layout,
        edge_style=edge_style,
        density=density,
        motion=motion,
        theme=theme,
        target=target,
        profile=profile,
    )
    raw = _eleganchart.render_resilient_json(text, from_fmt, output_format, opts)
    data = json.loads(raw)
    diagnostics = [
        Diagnostic(
            line=d.get("line"),
            column=d.get("column"),
            severity=d.get("severity", "error"),
            message=d.get("message", ""),
            snippet=d.get("snippet"),
        )
        for d in data.get("diagnostics", [])
    ]
    return ResilientRenderResult(
        ok=bool(data.get("ok")),
        recovered=bool(data.get("recovered")),
        family=data.get("family"),
        title=data.get("title"),
        output=data.get("output"),
        diagnostics=diagnostics,
    )


def recommend(text: str, *, from_fmt: str = "auto", target: str = "auto") -> Dict[str, Any]:
    return json.loads(_eleganchart.recommend_json(text, from_fmt, target))


def compare_html(text: str, *, from_fmt: str = "auto", target: str = "auto") -> str:
    return _eleganchart.compare_html(text, from_fmt, target)


def list_presets() -> Dict[str, Any]:
    return json.loads(_eleganchart.list_presets_json())


__all__ = [
    "Diagnostic",
    "ResilientRenderResult",
    "compare_html",
    "list_presets",
    "recommend",
    "render",
    "render_html",
    "render_resilient",
    "render_svg",
]
