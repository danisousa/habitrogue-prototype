# Pi harness v1

What the repository ships so that an agent running in [pi](https://github.com/earendil-works/pi) can work on habitrogue.

## Goal

A minimal setup that takes an idea to a merged pull request with pi's primitives only: skills, subagents and project settings. It ships no stack skills; the stack is decided through the pipeline itself and recorded in ADRs.

**Done when:** `/skill:grill-with-docs` on habitrogue runs in pi without missing anything.

## Skills

`.agents/skills/` holds the project skills (see `docs/agents/skills.md` and ADRs 0001 and 0003): grilling, grill-with-docs, domain-modeling, to-spec, to-tickets, implement, tdd, prototype, research, code-review, handoff, writing-for-agents, upstream-skills and setup-matt-pocock-skills. Most are adapted from `mattpocock/skills`, with a minimal port to pi:

- "Call the Skill tool with X" becomes "read the X skill".
- `code-review` delegates each axis to the `code-reviewer` subagent through `pi-subagents`.
- Labels, paths and tracker details live in `docs/agents/`, not in the skills.
- Invocation syntax is `/skill:<name>`.

## Subagents

Through `pi-subagents`:

| Agent | Model | Where |
|---|---|---|
| `scout` | Sonnet, without `write` | override in `.pi/settings.json` |
| `researcher` | Sonnet | override in `.pi/settings.json` |
| `code-reviewer` | Sonnet, read-only tools | `.pi/agents/code-reviewer.md` |
| rest | session model | — |

## Tracker

GitHub Issues on `danisousa/habitrogue`, configured by `/skill:setup-matt-pocock-skills` into `docs/agents/` and `AGENTS.md`.
