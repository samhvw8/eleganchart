# eleganchart

Rust-powered editorial SVG, HTML, Excalidraw, and diagram layout engine for Python.

## Install

```bash
pip install eleganchart
```

## Quick start

```python
import eleganchart

svg = eleganchart.render_svg(
    "flowchart LR\n  Client --> Gateway --> Ledger\n",
    preset="c4",
)
html = eleganchart.render_html(
    "flowchart LR\n  Client --> Gateway --> Ledger\n",
    motion="hover",
)
res = eleganchart.render_resilient("flowchart LR\n  Client --> Gateway\n  Gateway -->")
print(res.recovered, res.diagnostics)
```
