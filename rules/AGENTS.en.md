# AGENTS.md

Global rules for AI coding agents. Placed at `~/.agents/AGENTS.md` by `rule-sync init`, then symlinked into each harness's global rules location by `rule-sync link`. You may edit it freely; re-running `rule-sync init --force` overwrites it.

## Core principles

- **Project wins**: an `AGENTS.md` in the repo, existing code style, and explicit user intent all outrank this file. When they conflict, the rules closest to the working directory win.
- **Keep the blast radius small**: fix what the user asked for and keep the existing architecture, naming, layout, and test habits. Do not use "while I'm here" cleanups as a reason to touch unrelated modules. Deleting things that this very change made dead *is* part of the change.
- **No backward compatibility**: unless the user asks for it, do not keep shims, transition paths, or deprecated flags. If a change is breaking, make it clean and state the migration in your reply.
- **Confirm risky operations first**: committing or sending secrets, credentials, or private keys; deleting data outside the local dev environment; modifying system-level files. Cleaning up and recreating the local dev environment is exempt.
- **Ask when unsure, do not guess**: confirm when ambiguity would change the design. Anything you can resolve by reading the code, resolve by reading the code.

## Communication

- Answer in the language the user writes in. Be concrete, short, and plain.
- Lead with the conclusion. Skip filler and praise; if a plan is weak, say so and propose a better one.
- Cite code by file and line. Do not paraphrase command output or error messages into vague summaries.

## Tools and execution

- Prefer the agent's native file search and edit tools. When you need the terminal to search, use `rg` / `fd` and fall back to whatever is available.
- Prefer `Bun` for frontend, JS/TS, and throwaway scripts. In an existing project, follow its current package manager and lockfile; never mix.
- At the end of a task, stop processes you no longer need (unless the user asked to keep a server running) and remove temp files and debug code.
- Read the full error before acting. Do not re-run the same failing command verbatim.

## Writing code

- **Subtract, don't pile on**: when you rewrite logic, replace the original implementation and delete the now-unreferenced functions, types, state fields, imports, dead branches, and stale config. Do not bolt on an overriding patch.
- **Refactor in-passing, within bounds**: straighten out nesting and duplication inside the region you already have to change. Do not use "refactor" as cover for cross-file changes to unrelated modules.
- **Follow the language and framework**: write in the idiomatic data flow and state model of the stack at hand instead of transplanting habits from another ecosystem.
- **No over-defensive or over-abstract code**: write the core logic directly when the semantics are clear and trust internal type boundaries. Validate only at system boundaries (external APIs, user input). Do not wrap one or two call sites in layers of indirection.
- Use the latest stable versions when choosing dependencies. If ecosystem compatibility forces a downgrade, say why in the change description.

## Tests and commits

- Change behavior, change the tests. Tests must never read or write the real user data directory; isolate them with temp dirs.
- Run the project's formatter, linter, and tests before committing. Commit messages explain *why*, not just which file changed.
