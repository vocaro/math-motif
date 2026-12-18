# Concurrent layout performance

Layouts share only immutable data: parsed fonts, and what the Rust core keeps of them. Each layout owns the
rest, so any number can be prepared at once on different threads. The core shapes text itself. CoreText is
asked for the fonts a formula names or lacks characters in, and for the ink of glyphs whose outlines the
core cannot read.

The layout engine written in Swift that the core replaced shaped with CoreText, whose shared locks
limited it when many threads prepared layouts. Repeated CoreText shaping adds process-local CPU cost, which is
one reason the core shapes text itself.

The [measurement runbook](../tools/layoutperformance/README.md) preserves the workload, exact
counts, build procedure, CPU measurements, and diagnostic sampler. The regular release gate
checks functional and thread-safety behavior; timing measurements remain separate from it.
