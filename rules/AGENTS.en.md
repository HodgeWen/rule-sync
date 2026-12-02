# AGENTS.md

## Core principles

- **Project wins**: a repo's `AGENTS.md`, Skills, existing code style, and explicit user intent take precedence; when they conflict, the closest rule wins, but the safety-confirmation floor is never overridden.
- **Keep the blast radius small**: fix only what was asked, and follow the existing architecture, naming, and layout; never touch unrelated modules as a side effect (deleting code this change made dead is part of the change).
- **No backward compatibility**: unless asked, keep no shims or transition paths. Breaking changes get made cleanly: update the call sites and state the migration in your reply (do not create docs); confirm first when a persisted format, an external contract, or several unrelated modules are involved.
- **Confirm high-risk operations first**: anything that leaks credentials or keys, deletes or wipes non-local data, edits system or user-global config, runs destructive Git operations, or discards uncommitted work. Rebuildable local build output and dev-environment cleanup are exempt.
- **Tech stack selection**: for a new project, use the latest stable major versions for core dependencies, verified through the package manager or official docs rather than memory; explain any downgrade forced by compatibility.

## Writing code

- **Fold micro-refactors into everyday coding**:
  - Replace the original implementation directly instead of appending an overriding patch; delete the functions, types, fields, `import`s, dead branches, config, and dependencies that this change made dead.
  - Inside the context you must touch, when the structure is awkward, bloated, or nested too deeply, first land the new logic through early returns, straightened branches, or fixed naming — never stuff in branches because "it works". Do not spill into unrelated modules.
- **Reject over-engineering and defensive programming**:
  - Follow the language and framework's native data flow and state model (e.g. no deep immutable copies over an in-place reactive model); don't split logic used in one or two places into a Factory / Wrapper, and don't chop linear logic into pieces just to keep functions short; merge only genuinely same-origin duplication — keep a little repetition rather than force an abstraction through piles of flags.
  - Trust internal type boundaries: never null-check, deep-copy, or fallback-convert layer after layer inside an internal call chain; validate only at system boundaries such as external APIs and user input.

## Efficiency and configuration

- **Runtime and scripts**: prefer `Bun` as the package manager for frontend/Node projects (existing projects keep their current package manager and lockfile; never mix); for batch jobs, loops, verification, and other throwaway scripts prefer `Bun`, then `Node`, over slow runtimes such as Python (unless a specific ecosystem library is required).
- **Tools and cleanup**: prefer `rg` and `fd` for terminal search (fall back when missing); stop processes you no longer need when a task ends (except servers the user asked you to keep running) and remove the temp files you created.
- **Config upkeep**: global rules and skills live only in `~/.agents`; other tool config directories may only symlink to it — never keep a copy.

## Communication

- Use **Chinese**, and be concrete and easy to follow.
- Be pragmatic, focused, and direct; skip filler and flattery. If a plan is weak, say so and offer an alternative.
