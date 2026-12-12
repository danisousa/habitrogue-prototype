---
name: wait-what
description: "Stop. That last message did not land: re-explain it in Spanish, with context and detail."
disable-model-invocation: true
metadata:
  upstream:
    repo: mattpocock/skills
    path: skills/productivity/wait-what
    commit: 5863806
---

Wait, I don't understand where you've got to here. Re-explain it in Spanish, for someone who missed the last few steps:

1. Start with the context: what we were doing, why, and where it stands now.
2. Then walk through what you said one step at a time, in short, plain sentences — one idea each.
3. Explain every technical term the first time it appears. For domain concepts, use the terms from `/GLOSSARY.md`.
4. Prefer detail over brevity: spell out a skipped step rather than compress it. Point to a concrete file or command in this repo when it makes the idea tangible.
5. End with what is decided and what, if anything, I need to answer.

This answer overrides any terse or compressed response style active in the session. Code, commands, paths and errors stay verbatim.
