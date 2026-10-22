---
name: risen-devlog
description: Write entries in risen-mods DEVELOPMENT_LOG.md and keep task state in OpenSpec changes (openspec/changes/*/tasks.md) or, for not yet migrated stages, TODO.md. Use after finishing any action, test, deployment or user report, and when adding or closing a task.
---

# Task state and DEVELOPMENT_LOG.md

Every agent session reads these - keep them short; details belong in `notes/*.md`.

## Where tasks live (migration to OpenSpec, started 2026-10-22)
- Active plan = OpenSpec changes in `openspec/changes/`. Run `openspec` from `risen-mods/` with
  `OPENSPEC_TELEMETRY=0`: `openspec list` (progress), `openspec show <change>`, `openspec validate <change> --strict`.
- Editor core/CLI/GUI and physics (work order items 1-4) are already there; each change's `proposal.md`
  carries its resume point. Stages not yet migrated (5.x mods, backlog, Stage 7) stay in TODO.md until
  migration session 3 - see the checklist at the top of TODO.md.
- Close a task in `tasks.md`: `- [x]` + one short "how/evidence" line (tests, `build/tests/<dir>`, notes file).
  New work = new task in the matching change, or `openspec new change <kebab-name>` with proposal + tasks.
- When a change is complete: log entry, current notes, then `openspec archive <change>` (moves its delta
  specs into `openspec/specs/`). Do not archive without the user's agreement.
- Format rules for artifacts: `openspec/config.yaml` (English, mod-*/editor-* spec prefixes).

## DEVELOPMENT_LOG.md
- Section `## YYYY-MM-DD`, newest day on top; entries inside a day in ascending time order.
- Entry: `- HH:MM — <what was done>. <check result>. <state left>.` Local time Europe/Kaliningrad (UTC+02:00);
  never invent times of past sessions.
- 1-3 sentences, about 300-500 characters. Include only: what changed, how it was verified (counts, not lists),
  which build/backup is installed (timestamp, backup id), what is pending for the user.
- Mark clearly: prepared test vs user-confirmed result. Quote the user's verdict briefly; don't generalize it.
- Don't repeat unchanged facts (DLLs that stayed the same, "no commit/push") in every entry.

## TODO.md (only stages not yet migrated)
- Plan + findings. Item: `- [ ] <goal>` with indented lines: key findings, limits, evidence path, next step.
- Close with `- [x]` plus a short "how" (2-4 lines) and the date; move long reasoning into notes.
- Open problems (crashes, failed tests) stay visible until resolved; never delete or soften them.
- One item per user-visible feature/test; sub-items `  - [ ]` for steps.
- A new feature without a TODO item is a bug: add it when you start coding, not after.

## Before writing
`git status --short` - keep others' unfinished changes. Verify facts (file timestamps, hashes, log lines)
instead of copying old entries.
