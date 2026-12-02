# AGENTS.md

Global rules and skills are maintained in `~/.agents`; other tool config directories may only symlink to it — never keep an independent copy.

## Core principles

- **Project wins**: an `AGENTS.md` in the repo, the repo's `SKILLs`, existing code style, and explicit user intent all outrank this file. When they conflict, the rules closest to the working directory win.
- **Keep the blast radius small**: fix only what the user asked for, and keep the existing architecture, naming, layout, and test habits. Do not use "while I'm here" cleanups as a reason to touch unrelated modules (deleting things this very change made dead *is* part of the change and does not count).
- **No backward compatibility**: unless the user explicitly asks for it, do not keep shims or transition paths (they pile up into a mess fast). When a change is genuinely breaking, make it clean and state the migration in your final reply (do not create docs unless asked); if it touches a persisted data format or an external contract, confirm with the user first.
- **Confirm risky operations first**: anything that may leak sensitive content (committing, printing, or sending secrets, credentials, private keys), deleting or wiping data/databases outside the local dev environment, or deleting or modifying system-level files. Cleaning up and rebuilding the local dev environment is exempt.
- **Tech stack selection**: for a brand-new project, prefer the latest stable major versions of core stack and dependencies; if ecosystem or plugin compatibility forces a downgrade, state the reason explicitly when initializing.

## Communication

- Use **Chinese**, and be concrete and easy to follow.
- Be pragmatic, focused, and direct; skip filler and flattery. If a plan is weak, say so and offer an alternative.

## Efficiency

- **Tool preference**: prefer the agent's native file search tools. When you need the terminal to search, prefer `rg` / `fd` and fall back to whatever is available.
- **Runtime and scripts**: prefer `Bun` (runtime plus package manager) for frontend, JS/TS, and throwaway scripts. In an existing project, strictly follow its current package manager and lockfile; never mix.
- **Cleanup**: stop processes you no longer need when a task ends (unless the user asked to keep a server running) and remove the temp files you created.
- **Lessons learned**: when you hit a repeatable error pattern that generalizes across projects, propose a distilled general rule; write it into this file only after the user agrees. Skip one-off or project-specific issues.

## Writing code

- **Subtract, don't pile on features**
  - Counter-example (modify-and-append): instead of replacing the original implementation when rewriting logic or adjusting rules, bolt an overriding patch onto the end, or leave unused helpers, types, state fields, `import`s, and stale config in place, creating dead code.
  - Right way (replace and clean up in sync): removing what this change made dead *is* part of the work — modify or replace the original implementation directly, and delete the now-unreferenced code, dead branches, unused rules, stale config, and redundant dependencies along with it.
- **Refactor as part of daily coding, but stay in bounds**
  - Counter-example: in a function you already have to touch, you know the logic has grown into layers of nesting or repeated copies, yet you keep stuffing branches in because "it works"; or, the other way round, you make sweeping cross-file changes to unrelated modules under the banner of "refactoring".
  - Right way: only inside the **local context you must change this time**, straighten out bloated branches, merge duplicated logic, or fix local naming, so the region you touched comes out cleaner and tech debt does not snowball.
- **Do not over-engineer; follow language and framework idioms**
  - Counter-example 1 (transplanting habits across ecosystems): mechanically moving another ecosystem's habits (e.g. deep immutable copies on an in-place reactive model) into this one, producing redundant, inefficient wrappers that obscure intent.
  - Right way 1 (follow the native model): write directly against the current language and framework's idiomatic data flow and state model; copy only when you genuinely need a snapshot or an isolated draft.
  - Counter-example 2 (over-defensive, over-abstract): splitting trivial one-or-two-call-site logic into layers of Factory / Wrapper, or null-checking, deep-copying, and fallback-converting layer after layer on an internal, fully controlled call chain.
  - Right way 2 (get to the point): write the core logic directly when the semantics are clear; trust internal type boundaries and validate only at system boundaries (external APIs, user input).
