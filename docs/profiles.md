# Durable profiles and aliases

`nms profiles` keeps local IDs for save roots, account directories, physical
replicas, and profiles. A profile is a local identity that may contain more
than one explicitly linked replica. Names, account folders, slots, file times,
and matching native save keys never merge profiles automatically.

## Commands

The documented option position is before the action:

```text
nms profiles [--app-dir DIR] register PATH
nms profiles [--app-dir DIR] refresh
nms profiles [--app-dir DIR] list [--json]
nms profiles [--app-dir DIR] alias PROFILE_ID LABEL
nms profiles [--app-dir DIR] unalias PROFILE_ID
nms profiles [--app-dir DIR] account-alias ACCOUNT_ID LABEL
nms profiles [--app-dir DIR] account-unalias ACCOUNT_ID
nms profiles [--app-dir DIR] link REPLICA_ID PROFILE_ID
nms profiles [--app-dir DIR] separate REPLICA_ID
```

Without `--app-dir`, the registry lives in `~/.nms-copilot`. `register PATH`
accepts an existing account-container directory; it records its canonical
UTF-8 path and scans it. Re-registering that canonical path through another
spelling, including a symlink, reuses its root ID and refreshes it. A complete
empty root is allowed. Immediate empty subdirectories do not become accounts
until save-file evidence appears; a previously known empty account retains its
ID.

`refresh` rescans registered paths in their saved order. It does not silently
rebind a moved root. A root that cannot be found or resolves to a different
canonical path is marked unavailable and can recover when the original path
returns. Refresh commits observed positive rows even when another root or
account is partial. For partial scans, missing observations remain
unverified; complete scans can mark unseen known accounts or slots unavailable.
`list` reads only the registry and does not rescan saves. Its JSON output is a
single schema-versioned projection with IDs, labels, locators, statuses,
explicit home/link/separate relations, unresolved/conflict slots, and possible
copy associations. The JSON view contains no native save key or temporary
registry-write path.

IDs are lowercase hyphenated UUID-v4 values. Commands require the exact ID kind
shown by `list`; names and aliases are labels, not command selectors. Aliases
are trimmed to 1–120 Unicode scalar values and may not contain control
characters. Duplicate alias text is allowed. A profile alias replaces its
display label while `in_game_name` remains available in JSON. Account aliases
only relabel the local account folder.

Possible copy associations are suggestions. `link REPLICA_ID PROFILE_ID` is an
explicit user assertion that changes one live replica's effective profile. It
keeps that replica's immutable home profile and aliases. `separate` restores
the home profile and suppresses copy suggestions for that replica until it is
explicitly linked again. Retired replicas cannot be changed. A link never
transfers aliases, deletes history, or merges all replicas that happen to
share a name or native key.

## Native evidence and identity limits

The checked parser captures `CommonStateData.SaveUniversalId` from the same
deobfuscated JSON value used to build the validated save. Slice02 accepts a
nonzero unsigned 64-bit value as an unsigned JSON integer token, an ASCII
decimal string of 1–20 digits, or a prefixed hexadecimal string with 1–16
hexadecimal digits after `0x` or `0X`. It compares accepted values as `u64` and
retains their original token kind and spelling privately. Zero, missing,
malformed, null, Boolean, floating-point, exponent, and out-of-range values
remain non-decisive evidence; they do not make an otherwise valid checked save
invalid. This field is not a UUID or proof of global uniqueness. Equal keys in
different slots/roots are only possible associations, never automatic links.

The private accepted identity evidence is stored in `profiles.json` to support
reconciliation after restarts. It is omitted from `nms saves` JSON, profile
list JSON, human output, and debug formatting. No native key is printed by the
profile commands.

Within one account slot, a single decisive readable physical file or two
readable files with equal known keys can establish a current identity. Two
readable, different keys create a conflict. A present unreadable or unknown
partner makes a known key provisional. Conflicts do not select one key or
overwrite the last trusted name. A new provisional identity can be promoted
only while readable observations remain uninterrupted. After an unavailable,
unverified, or conflicting gap, a later readable unknown value cannot heal the
gap; later decisive evidence creates a new incarnation unless it corroborates
an already known key. File names, aliases, timestamps, and shared native keys
do not substitute for that evidence.

## Registry storage and recovery

Mutations write only `profiles.json` and the distinct stable `profiles.lock`
inside the application directory. Writers hold a nonblocking lock across
loading, validation, mutation, serialization, syncing, and atomic replacement.
If another writer owns the lock, the command exits nonzero with a retry
message; the existing registry bytes remain unchanged. Read-only listing of a
missing registry reports an empty registry and creates no directory or file.

Registry input is bounded at 16 MiB. Unsupported schema versions, invalid JSON,
invalid file types, and failed referential/invariant validation leave the data
file untouched and produce a nonzero error. Writes use a synced temporary file
in the same directory and atomic replacement; there is no delete-first
fallback. Pre-replacement failures preserve the previous bytes. The parent
directory is synced where supported; if that post-replacement sync fails, the
error explicitly says the replacement was already committed. Atomic rename
assumes a supported local filesystem and cannot promise survival of every
power-loss or hardware failure.

Profile operations read save files through the existing bounded checked
inventory. They do not write game saves, create a galaxy graph/cache, or modify
`config.toml`. `nms profiles list`, aliases, linking, and separating operate on
registry data only; `register` and `refresh` are the operations that scan
registered saves. Remembered selection and save-selector flags are reserved
for a later slice.
