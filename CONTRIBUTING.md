# Contributing guide

Rules to follow when working in this repository. The general workflow and architecture rules are in [CLAUDE.md](CLAUDE.md); product and architecture decisions are under `docs/`.

## Language

- Code, identifiers, commit messages, PR titles, documents, issues and PR descriptions: **English**
- Texts shown to users come from the locale files (`client/crates/core/locales/`); Turkish is the main language of the product.

## Branches

Each issue gets its own branch: `<type>/<issue-no>-<short-name>`

| Prefix   | When                                         |
| -------- | -------------------------------------------- |
| `feat/`  | New feature                                  |
| `fix/`   | Bug fix                                      |
| `chore/` | Infrastructure, tools, maintenance           |
| `spike/` | Technical exploration (the result is an ADR) |

Example: `feat/21-email-password-auth`

## Commit messages: Conventional Commits

Format ([conventionalcommits.org](https://www.conventionalcommits.org/)):

```
<type>(<scope>)?: <summary>

<body: what and why>

Closes #<no>
```

- **type:** `feat`, `fix`, `chore`, `docs`, `test`, `refactor`, `perf`, `ci`, `build`, `revert`
- **scope (optional):** the affected crate, package or feature: `access`, `identity`, `api-client`, `tasks`…
- **summary:** imperative mood, starts lower-case, no trailing period. The roadmap ID may be added at the end: `feat(identity): add password login (T0.3.2)`
- **Breaking change:** put `!` after the type (`feat(api)!: …`) and add a `BREAKING CHANGE:` line to the body.

PRs are **squash merged**, so the commit message that lands on `main` is **the PR title**. CI checks that the PR title follows this format (the `PR title` check).

## Pull requests

1. The PR description follows the template: `Closes #<no>`, related PRD and ADR items, test notes, checklist.
2. No PR is opened before the local checks pass:
   ```bash
   (cd server && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace)
   (cd client && cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace)
   ```
   If a file in the `pnpm` workspace changed (old client, documents covered by the format check, workflows), also:
   ```bash
   pnpm format:check && pnpm lint && pnpm typecheck && pnpm test
   ```
3. Nothing is merged before all CI checks are green.
4. A PR covers a single issue. If new work turns up, a new issue with a roadmap ID is opened.

## Issues

New issues use the **Task** or **Bug** template. Task titles start with the roadmap ID: `[T0.1.5] PR and issue templates`.

## Design skills (ADR-0028)

Two skills are used for interface work. Both live in the repository under `.claude/skills/`; their versions are pinned in `skills-lock.json`.

- **Impeccable** (`.claude/skills/impeccable`): general design principles and audits. Review every UI task against the principles; after a large layout change run `/impeccable critique`. The audit commands are written for web code; for `.slint` files only the principles and judging from screenshots apply. Its engine is closed source; on first run it downloads to `~/.impeccable/bin` and is verified against the digest in `scripts/engine-checksums.txt`. The post-edit check hooks are personal: `npx impeccable install --project --providers=claude -y` writes them to `.claude/settings.local.json`, which is not in git.
- **transitions.dev** (`.claude/skills/transitions-dev`, `transitions-polish`): transition animations. The recipes are web CSS; take the durations and curves, not the code, and implement them with Slint animations in the new client (ADR-0032). With "reduce motion" on, transitions are off (PRD `UX7`).
- The transitions.dev skills that make network calls (`transitions-agent`, `refine-live`, `transitions-ui-generation`) are not installed. Read the downloaded content before updating a skill.
