# The project owns its skills

habitrogue keeps its full project skill set in `.agents/skills/`, with no shared skills repo and no global directory for project skills. A shared skills repo loaded from a global path was considered and dropped: any global copy would shadow or drift from the copy in the repo, and contributors would need it installed to get the same behaviour. The cost is accepted: an improvement made to a skill elsewhere reaches habitrogue only by copying it by hand, and adapted skills stay in sync with `mattpocock/skills` through `upstream-skills`.
