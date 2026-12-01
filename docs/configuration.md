# Configuration and save selection

Use an explicit save path when you want to be certain which game the copilot is reading:

```bash
nms info --save /path/to/save.hg
nms-copilot --save /path/to/save.hg
```

The one-shot CLI and Copilot startup use the same profile-aware selector. The REPL and headless server resolve once before loading the model, cache, watcher, or MCP transport.

## Selecting a save in the CLI

`nms saves` lists discovered accounts and their occupied save slots. Slots 1–15 correspond to the canonical files `save.hg`, then `save2.hg` through `save30.hg`, paired as manual and auto saves.

```bash
nms saves
nms info --profile "main - Xbox"
nms find --account "My Xbox saves" --slot 5 --biome Lush
nms profiles use "main - Xbox"
nms list --save /path/to/save.hg bases
nms show --save /path/to/save.hg base "Home"
```

Save selection follows these rules:

1. An exact `--save` path wins over the historical `--slot` flag. It cannot be combined with `--profile` or `--account`.
2. `--profile SELECTOR` matches an exact case-sensitive profile alias, in-game name, Profile ID, or Replica ID. A profile with multiple live replicas reports each replica ID and account/slot guidance.
3. `--account SELECTOR --slot N` matches one exact account alias or Account ID and slot. A bare `--slot N` uses the remembered selection's account; otherwise it succeeds only when one candidate exists across accounts.
4. `nms profiles use SELECTOR` deliberately remembers a registered profile or replica. `nms profiles use --save PATH` remembers a validated exact physical file.
5. One-shot selectors and environment overrides do not change the remembered selection. Without an explicit selector, commands reopen the last deliberate choice, then accept a sole candidate. Ambiguity and unavailable remembered saves are errors; `nms` does not select a globally newest save.

`--slot` accepts only 1–15. Put `--save` before a nested target such as `list bases` or `show base`, as in the examples above. Static commands such as `list galaxies`, `convert`, `saves`, and completions do not load selection state.

## Selecting a save in the REPL or server

The application checks explicit selectors, `NMS_SAVE_FILE`, `NMS_SAVE_DIR`, changed legacy TOML settings, the remembered choice, and then a sole candidate. When no deliberate choice exists and several candidates are available, the native REPL offers a chooser; headless and piped startup return an actionable error. Escape or Ctrl-C cancels before model/cache/watcher startup and does not change selection. `--setup` forces the chooser even when a remembered or sole choice exists.

```bash
nms-copilot --setup
nms-copilot --headless --save /path/to/save.hg
```

Configuration lives in `~/.nms-copilot/config.toml`. For a fixed file:

```toml
[save]
file = "/path/to/save.hg"
```

Alternatively, set `dir` to one account directory to choose its newest file within that directory. `NMS_SAVE_FILE` takes precedence over `NMS_SAVE_DIR`; both are one-shot and are not copied into the migration receipt. Paths in TOML and environment variables are taken literally; use an absolute path rather than `~`.

The legacy `save.path` setting is still accepted. Resolution checks `save.file`, legacy `save.path` as a file, `save.dir`, then legacy `save.path` as a directory, with directory scans limited to that one account folder. A successful deliberate migration records the original path/file/dir values and selection atomically in `profiles.json`; `config.toml` remains byte-for-byte unchanged. Unchanged migrated settings do not override a later `profiles use`; changing a nonempty legacy path applies and records that selection. Removing legacy path keys leaves the remembered choice in effect. An explicit `--save` also takes precedence over `--setup`.

## Watching and caching

Both features are enabled by default:

```toml
[watch]
enabled = true
debounce_ms = 500

[cache]
enabled = true
```

Changes take effect at the next application start. Set `watch.enabled = false` to keep the startup atlas without ingesting later saves. Set `cache.enabled = false`, or pass `--no-cache`, to bypass cache reads and writes. Disabling one feature does not disable the other.

Unregistered exact paths retain the existing per-path cache behavior. Registered selections use `~/.nms-copilot/profiles-cache/<Replica ID>/<save filename>/galaxy.rkyv`, so separate physical files for one replica (such as `save.hg` and `save2.hg`) cannot reuse each other's atlas. If `cache.path` names a custom cache file, registered selections use a `profiles-cache/<Replica ID>/<save filename>/galaxy.rkyv` directory beside that file. `--no-cache` disables reads and writes for both layouts:

```toml
[cache]
enabled = true
path = "/path/to/copilot-cache.rkyv"
```

The default mapping uses the immediate directory name and file stem, so distinct source paths with the same pair can collide. Give such sources distinct cache paths. See [live updates and cache behavior](live-atlas.md) for rebuilds and failure handling.

## Terminal and server settings

A few useful application settings are:

```toml
[display]
show_banner = true
show_system_banner = true
color = true

[defaults]
warp_range = 2500

[mcp]
host = "127.0.0.1"
port = 5099
```

`display.color` controls startup art color; it is not a table-palette selector. Configurable table themes and some other stored display/query settings are not wired into the application yet. Use [REPL session commands](exploration.md) for interactive reference, biome, and warp-range settings.

`--http ADDRESS` overrides the configured listener in a standard REPL build or selects HTTP in headless mode. See [HTTP MCP](mcp-http.md) for connection and smoke-test examples, and [shell completions](shell-completions.md) for terminal setup.
