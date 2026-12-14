/**
 * Taracea — cross-platform UI framework for systems tools.
 *
 * `0.1.0` publishes the `taracea:app/guest@1` ABI family. The Rust crates
 * carry the runtime; this package pins the name, the ABI string and the
 * version for JavaScript consumers.
 */

/** The ABI family this framework implements. */
export const ABI = "taracea:app/guest@1";

/** The concrete WIT package version. */
export const ABI_PACKAGE = "taracea:app@1.0.0";

/** Version of this package. */
export const VERSION = "0.1.0";

/** One-line description of the project. */
export function about() {
  return "Taracea — one interface, three media.";
}
