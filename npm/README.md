# @taracea/core

Name-holding release of **Taracea**, a cross-platform UI framework for systems
tools: one Rust core, rendered as terminal cells, desktop windows and browser
documents.

The runtime lands in `0.1.0`. This package exists to pin the name and the ABI.

```js
import { ABI, VERSION, about } from "@taracea/core";

ABI;      // "taracea:ui@1"
VERSION;  // "0.0.1"
about();  // "Taracea — one interface, three media."
```

License: MIT OR Apache-2.0.
