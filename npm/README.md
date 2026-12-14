# @taracea/core

**Taracea**, a cross-platform UI framework for systems tools: one Rust core,
rendered as terminal cells, native windows and browser documents.

`0.1.0` publishes the `taracea:app/guest@1` ABI family. The Rust crates carry
the runtime; this package exposes the ABI string and the version for JavaScript
consumers.

```js
import { ABI, ABI_PACKAGE, VERSION, about } from "@taracea/core";

ABI;          // "taracea:app/guest@1"
ABI_PACKAGE;  // "taracea:app@1.0.0"
VERSION;      // "0.1.0"
about();      // "Taracea — one interface, three media."
```

License: MIT OR Apache-2.0.
