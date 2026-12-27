# Security policy

## Reporting a vulnerability

Report a vulnerability privately, not in a public issue or pull request. Use GitHub's **Report a vulnerability** button under the Security tab of [vocaro/math-motif](https://github.com/vocaro/math-motif/security/advisories/new) (private vulnerability reporting). Include the MathML or code that triggers it, the platform and the library version, and what you expected to happen.

Reports are normally acknowledged within a few days, and a fix and its disclosure are coordinated with you.

## Supported versions

The latest release receives security fixes.

## Scope

Math Motif parses and lays out MathML, which an app often receives from sources it does not control. That input is the main attack surface. The library bounds depth, node count, text length, dimensions, table and line-breaking work, and refuses document type declarations to prevent external entity loading. The bounds and what they do not cover are in [Bounds and limitations](doc/user-guide.md#bounds-and-limitations).

In scope: the Swift package, the Android package, the Windows library with its C++ header and .NET package, the Rust core and its C interface, in a release or on `main`. Crafted markup or font data that crashes, hangs, uses unbounded memory or stack, loads an external resource, or reads or draws outside what the library was given is a vulnerability.

Out of scope: what a host app supplies and is responsible for, such as the images it resolves for an `mglyph`'s `src` and custom speech vocabularies; and the tools under `tools/` and `scripts/`, which run only on a developer's own Mac.
