# Read-only save inventory

**nms saves** scans supported synced save.hg and numbered save files without
changing them or selecting an active save. With no --root, it uses the
existing platform-specific save root. Each repeated --root PATH is a
directory that contains account directories:

~~~text
nms saves
nms saves --root "/path/to/NMS" --root "/backup/NMS"
nms saves --root "/path/to/NMS" --details
nms saves --root "/path/to/NMS" --json
~~~

The flat human table shows the in-game save name, a temporary scan-local
account label, slot, manual/auto read status, the preferred physical type,
active context, last-recorded platform, file update time, and preferred-file
status. File update time describes the file's modification timestamp; it does
not mean the save was played or visited then. Platform is the last value
recorded in that save and does not prove platform of origin.

Account labels such as **Local account 1** follow deterministic root and account
directory order. They last for one scan only and are not registrations or
stable account IDs. Duplicate save names include an account and slot
disambiguator. An empty valid save name displays as **Unnamed save · slot N**.
Paths and physical account names are hidden in the default human table.

--details prints source and account paths, both manual and auto physical
files, each file's timestamp/status/metadata, and diagnostics. If the newest
file is unreadable or invalid, that failure remains preferred and is shown
with an unavailable label. An older partner's metadata appears only under that
older physical file in details; it is never substituted as the preferred
save's name.

## JSON schema version 1

--json writes one report object to stdout. Its top-level fields are
schema_version, roots, and flat saves. Root entries preserve input order,
canonical paths where available, status, diagnostics and duplicate_of for
later canonical-equivalent inputs. Save rows are ordered by root, account
directory name and numeric slot. A row contains root/account locators, the
temporary account label, slot, preferred display name/type and manual and
auto objects (null when that physical file is absent).

Each physical object contains a path, type, file_updated, status, optional
metadata and optional diagnostic. file_updated is either null or an object
with Unix seconds and nanoseconds. Metadata contains the original save_name,
active_context and recorded_platform. Diagnostic codes are stable snake_case
values, including root_unavailable, account_enumeration_failed,
account_scan_failed, raw_size_limit_exceeded, decoded_size_limit_exceeded,
file_changed_during_read, file_unreadable, invalid_compressed_save, and
invalid_save.

Names, paths, slots and platform tokens are physical observations. They do not
establish that two rows represent the same logical save. The inventory does
not add aliases, select saves, merge roots, interpret native IDs, or read
native console containers.

The default per-file input limit is 64 MiB and the aggregate decoded limit is
256 MiB. Work proceeds one file at a time. These byte limits bound input and
decoder buffers; they do not promise a specific memory-resident size or CPU
time. A length or modification-time change detected during a file read is
reported as changing; the command does not retry or claim an atomic
snapshot.

Root and file errors remain in the report. A completed empty root is a
successful scan. The process exits 0 when at least one distinct root scan
completes, even if some files or accounts had errors. It exits 1 when no root
scan completes; --json still writes the report in that case. Clap usage
errors and serialization failures remain errors on stderr. Human and JSON
inventory output are noninteractive and contain no ANSI formatting.
