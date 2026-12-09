---
name: learn-from-pr
description: Implement an issue while the owner learns Rust from it, from design to merge; or run a learning checkpoint.
argument-hint: "<issue number> | checkpoint"
disable-model-invocation: true
---

Implement the issue the user names as a **lesson-bearing PR**: the owner, a Rust beginner, makes the design decisions, reviews the diff before any automated review, and learns what the PR introduces before it merges. The teaching state lives in the learning workspace `../habitrogue-learning/`: read its `MISSION.md`, `NOTES.md` and `learning-records/` first. Where this skill and `implement` or `teach` conflict, this skill wins.

Explain every Rust construct you put in front of the user in plain words the first time it appears, anchored to a path and symbol in this repo.

With the argument `checkpoint`, go straight to **Checkpoint**.

## 1. Re-anchor

Read `.agents/skills/implement/SKILL.md` and run its **Re-anchor** section. Done when every anchor of the issue resolves on the current tree.

## 2. Guided design

Put each design decision the issue leaves open to the user, one at a time: the types and their names, the module each piece lives in, the seams `tdd` will test, and the names of the behaviours the tests cover. For each one give the options, what each means in Rust and for the design principle at stake, and your recommendation. Wait for the answer before the next. Done when the plan for `implement`'s **Build** section is made entirely of the user's answers.

## 3. Build

Run `implement`'s **Build** section with that plan, writing the rustdoc `AGENTS.md` requires on everything new, and commit to the branch. The code review waits for step 4. Done when the branch is committed and `cargo test` and `cargo clippy` pass.

Read the PR log in `NOTES.md`. When the last two PRs had no **hand change**, pick a change of a few lines that exercises what this PR introduced (a rename, moving a function, a new test case) and guide the user through it: say what to change and why, let them type it, then have them run `cargo test` and `cargo clippy`. Done when both pass and the change is committed.

## 4. Owner review, then code review

Ask the user for their verdict on `git diff main...HEAD`, with their own arguments, before you give any opinion on the diff. Keep it verbatim for step 5.

Then read `.agents/skills/code-review/SKILL.md` and follow it against `main`. Present the findings beside the user's verdict in three groups: seen by both, seen only by the review, seen only by the user. Fixes land as new commits. Done when every finding is fixed or dismissed by the user.

## 5. Lesson, in another session

Pick the lesson type: an **HTML lesson** when the PR introduces a Rust concept absent from the workspace's reference glossary, a **recall quiz** in chat when everything in it is already there.

Read `.agents/skills/handoff/SKILL.md` and follow it, focused on teaching this PR: the lesson type, the branch and diff command, the concepts to cover, the user's verdict and the gaps step 4 exposed. The next session runs `/skill:teach`, updates the annotated walkthrough in `reference/` of every file the PR touched, and writes a learning record. Give the user the handoff path.

Wait for the user to confirm the lesson. Done when a learning record newer than this run exists in `../habitrogue-learning/learning-records/`. If the lesson changed the user's mind about the PR, return to step 4's fixes first.

## 6. Merge

Add a row to the PR log in `NOTES.md`: the PR, the issue, whether it had a hand change, and the PRs since the last checkpoint. Then push, open the PR and merge it. Done when the PR is merged; when the count reached 4, continue to **Checkpoint**.

## Checkpoint

Read `.agents/skills/grilling/SKILL.md` and grill the user on real code from `src/` against criteria 1–5 of `MISSION.md`. Write a learning record with which criteria held, and reset the count in `NOTES.md`. A criterion that did not hold gets reinforcement lessons through `teach`. When every criterion has held and the user has written the ADR of criterion 6, record in `MISSION.md` that learning mode is over. Done when the learning record exists.
