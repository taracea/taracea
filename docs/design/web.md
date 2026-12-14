# Web host

> Normative interface: [`docs/contracts/host.md`](../contracts/host.md). The
> crate is `taracea-host-web`.

The web host turns the same semantic tree and shared geometry into a DOM mirror.
This is the first browser slice: the app runs in the embedder for the preview,
the host computes pixel geometry, and the browser renders real elements, text
and ARIA. Moving the app to the wasm component with `jco` is the next step and
does not change the tree, layout or event contracts.

## Test server

The preview server binds `0.0.0.0:5180` by default.

```sh
cargo run -p taracea-demo-host --bin taracea-files-web -- /path/to/dir
```

It serves the `FilesApp` sample backed by `FilesBroker` and a single in-memory
session. This is a test harness, not a production embedder: there is no auth,
TLS, multi-session isolation or persistence. `TARACEA_WEB_ADDR` can override the
address for a different port.

## Frame

`WebHost::state()` returns one JSON frame per request:

```json
{
  "viewport": {"width": 1200, "height": 800},
  "theme": "dark",
  "color": "srgb",
  "palette": {
    "surface": "#0f1419",
    "surface_raised": "#171d24",
    "text": "#e6edf3",
    "text_muted": "#9aa7b3",
    "accent": "#4c9aff",
    "accent_text": "#08111a",
    "danger": "#ff7b72",
    "focus": "#4c9aff",
    "selection": "#1f3a5f",
    "disabled": "#5c6773"
  },
  "focus": 4,
  "hover": 23,
  "caret": null,
  "nodes": [
    {
      "id": 4,
      "parent": 3,
      "kind": "button",
      "role": "button",
      "rect": {"x": 8, "y": 48, "width": 56, "height": 16},
      "label": null,
      "text": "Refresh",
      "action": 1,
      "key": null,
      "focusable": true,
      "disabled": false,
      "selected": null,
      "checked": null,
      "expanded": null,
      "clips": false,
      "style": {"color": "#e6edf3", "background": "#171d24", "bold": false},
      "lines": [
        {"x": 8, "y": 48, "width": 56, "height": 16, "text": "Refresh"}
      ]
    }
  ]
}
```

Nodes are pre-order. `rect` and `lines` are absolute viewport pixels after the
host's scroll offsets. The client places each node inside its parent, so a
scroll container with `clips = true` clips its descendants with CSS overflow.
The palette is the same ten semantic tokens as the terminal host; the app still
never names a color.

## Client

`apps/demo-host/web` contains the embedded assets:

- `index.html` — a `role="application"` stage with `aria-activedescendant`.
- `style.css` — surface, text, accent, focus and disabled colors from CSS
  variables; monospace metrics matching the host's cell.
- `app.js` — fetch, DOM mirror, ARIA, pointer and keyboard mapping.

Each node is a `div` with `data-id`, absolute `left/top/width/height`, and a
role. Text blocks become line `div`s using the engine's byte ranges. The focus
ring is an inset outline in the `focus` token. A focused textbox gets a blinking
caret at the host-provided position. Buttons, tabs and textboxes get a subtle
raised background; selected tabs use `accent`/`accent_text`.

The stage keeps DOM focus and maps keys to portable chords. Tab moves focus;
Enter/Space activate; printable keys edit the focused textbox; PageUp/PageDown/
Home/End scroll; clicking focuses and activates through the host's hit test;
the wheel scrolls the nearest container. The browser owns standard `Ctrl`/`Cmd`
shortcuts such as reload, so the preview offers the Refresh button as the
reliable path to a new listing.

## Shared host machinery

`taracea-host-core` owns focus order and anchors, scrolling, clipping and the
command trace. The terminal, web and headless hosts use the same functions, so
focus survives keyed updates and scroll offsets clamp the same way in every
medium.

The web trace uses the same `create`, `update`, `remove`, `bounds`, `text`,
`focus`, `scroll`, `theme` and `paint` commands. The `scroll` payload is in
logical pixels for the web and in logical units for the terminal.

## Performance

- `WebHost` commits a revision only when the tree, focus or scroll actually
  changes. An ignored pointer move or key is a no-op: no layout, no new frame.
- The client sends the revision with each event. If the server has nothing new,
  it returns `{"revision": n, "unchanged": true}` and the client does no JSON
  parse or DOM work.
- Mouse moves are sent only when the DOM target changes. Hover is applied
  locally, so the outline does not wait for a round-trip.
- Renders are coalesced with `requestAnimationFrame`; only the latest state is
  drawn.
- Typing still recomputes layout because the tree changes. Run the preview with
  `--release` for the intended speed; debug builds spend most of the time in the
  layout engine.
- The workspace compiles taffy and the text-shaping dependencies at `opt-level
  = 2` even in dev, so `cargo run` is usable for a small sample. The workspace
  crates keep their fast debug rebuilds.

## Not in this slice

- running the wasm component in the browser with `jco`;
- canvas text metrics instead of the deterministic monospace metrics;
- worker isolation;
- browser-native IME/composition and a hidden input;
- selection, clipboard and dialogs;
- Playwright DOM snapshots and axe checks;
- multi-session isolation and production hardening.

The preview is deliberately a server-side app so the tree, layout, focus,
scrolling and broker can be exercised in a browser before the wasm boundary
moves client-side.
