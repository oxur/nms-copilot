---
project: project04-music-player
status: planned
depends-on: []
blocks: []
related:
  - project01-mvp
  - project02-personal-atlas
---

# Project04 — Music player

Version: 0.1 — 2026-11-30. Stage: project definition; scaffold only.

## Purpose and authorized scope

Create a music player that runs inside the NMS Copilot REPL. Duncan requested this project while another non-overlapping project is in progress, with slug `music-player` and a top-level `artifacts/research/nms-music-gen/` directory.

This kickoff establishes the planning home, initial acceptance ledger and research directory. Playback behavior, music sources, architecture and the delivery roadmap remain to be agreed. The research directory's name preserves Duncan's requested topic; generation is not yet an approved delivery requirement or commissioned investigation.

## Initial finish line

The agreed music-player experience is usable from the REPL, composes with existing atlas use, and passes independent review and Duncan's acceptance. The [ledger](ledger.md) records this initial capability contract. Refine its observable journeys with Duncan before implementation; this scaffold is not an implementation-ready design.

## Dependencies and parallel work

No dependency on completion of Project02 is introduced. Existing REPL capabilities are the intended host; inspect and pin the actual source baseline when implementation is prepared. Agree integration destination and ownership of any shared REPL files before concurrent source changes. This project does not inherit Project02's atlas, persistence or save-selection delivery obligations.

## Decisions to settle with Duncan

- Music sources and the intended first listening journey.
- Playback controls, command vocabulary and behavior while using other REPL commands.
- Supported audio formats and platforms; playback backend and dependency choices.
- Any playlist, library, configuration or persistence requirements.
- Whether NMS music generation should be investigated, and the concrete question, consumer, budget and stopping condition if so.

These are open decisions, not accepted feature commitments.

## Roadmap and current status

No arc is active. The first usable increment will be agreed REPL playback of a chosen music source; its exact boundary and acceptance journey remain open. Write the capability roadmap after project definition and design establish those choices, then detail only the next arc and slice near execution. No arc directories, slice assignments or close records are created at this stage.

## Workflow and authority

Use the framework's default Two-Contributor Workflow. This chat prepares the project scaffold with Duncan; an implementation contributor and independent reviewer are not yet assigned. Implementation kickoff, consequential design choices and project acceptance remain with Duncan. Neither Autonomous nor Expedited Mode is selected here. Slice review uses `cdc-verification.md`; project closure requires independent composition evidence plus Duncan's acceptance.

## Artifact convention

Planning branch: `planning`. Worktree: `.worktrees/planning`. Project directory: `project04-music-player/`.

Duncan's explicit project-level research home is `artifacts/research/nms-music-gen/`, to preserve future source material and findings for that topic in one place. Creating the directory starts no research. Other slice-produced artifacts use their owning slice's `artifacts/` directory by default. Future research assignments must name their agreed scope and artifact location.

## Version history

- **0.1 — 2026-11-30:** Duncan requests a REPL music-player project and the project-level NMS music-generation research directory. Create the initial definition scaffold and open capability ledger; requirements, design and arc decomposition remain pending. Duncan confirms retaining the existing Project03 client/gameplay reservation and assigning music-player to the available index 04.
