# Supplemental CC assignment — bind registered cache to the chosen file

Issued 2026-11-20 on the active Slice04 candidate before handoff. Continue in the same source worktree from the same accepted Slice03 base. Keep both prior prompts and all rows.

The CDC process replay warmed a registered manual `save.hg` with voxel 101, then produced the same native identity in `save2.hg` with voxel 132 and a timestamp newer than the manual but earlier than the cache. A standard restart displayed `Gravitino Autosave`. The warm MCP location still returned 101, while a cold `--no-cache` startup returned 132. The logical replica namespace was shared by two concrete input files. Synchronized archives can preserve exactly this ordering.

Keep the stable replica identity as the parent cache namespace. Separate its concrete physical basenames for both default and configured cache locations, using a fresh deterministic path such as `<replica>/<save filename>/galaxy.rkyv`. Existing unregistered exact paths keep their established contract. The new registered loader should ignore the prior ambiguous flat cache. Document the registered layout and use it identically for startup and switch. Preserve the precommit cache-write fence and watcher ownership.

Require a positive warm-manual then newer-in-slot autosave startup on both layouts. The warm and cold location reads must agree. Report under SW-05 as a separate cache negative from the watcher identity and old-event cases.
