# habitrogue

## Agent skills

### Issue tracker

GitHub Issues on `danisousa/habitrogue`, via `gh`. See `docs/agents/issue-tracker.md`.

### Skills

Adding, editing or updating a skill: read `docs/agents/skills.md` first.

### Domain docs

Single-context: `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

## Code comments


- `//!` at the top of every module: its responsibility.
- `///` on every `pub` item: what it is, in `GLOSSARY.md` terms, and what it returns or when it fails.
- `//` only for a non-obvious why.
- Never explain Rust mechanics (`?`, `&mut`, `Box<dyn>`) in comments.
