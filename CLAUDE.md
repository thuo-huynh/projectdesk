# ProjectDesk

Local-first desktop project management for IT outsourcing teams, with two-way Excel sync. Single user (the PM), offline, Tauri 2 + React.

Read before working: `docs/SPEC.md` (what to build, by phase), `CONTEXT.md` (domain vocabulary; use its terms in code, tests and issues), `docs/adr/` (decisions not to undo silently). Mockups: `docs/design/`. Sample synced workbook: `docs/samples/MobileBanking-ABC.xlsx`.

## Layout

- `crates/core` (`projectdesk-core`): all domain rules, the SQLite store, migrations, the sample seed, and later the Excel sync. No Tauri dependency (ADR 0002).
- `src-tauri`: thin shell. A command parses arguments, calls one core function, maps errors to strings. No logic.
- `src`: React app. `src/lib/api.ts` is the only file that may call `invoke` (ESLint enforces it); components get the `Api` through `useApi()`.

## Conventions

- TypeScript strict; Tailwind using the token colors from `src/styles/tokens.css` (`bg-bg`, `text-text-muted`, `bg-accent`…). Never hard-code a hex color in a component.
- Every UI string goes through `t()` with a key in `src/i18n/en.json`. The UI is English.
- Dates are ISO `yyyy-mm-dd` strings, no time. Format them only through `src/lib/dates.ts`.
- Schema changes: add `crates/core/migrations/000N_name.sql` and append it to `MIGRATIONS`. Never edit a merged migration.
- Rust types crossing to the frontend derive `Serialize` with `rename_all = "camelCase"`; mirror them in `src/lib/api.ts`.
- Keep the UI minimal (SPEC section 7): one accent color for data, one primary (black) button per screen, secondary info behind a click.

## Testing

Test-first, at agreed seams only, through public interfaces (see the `tdd` skill):

- Core: `Store` and other `projectdesk_core` public functions, in `crates/core/tests/`. Use `Store::open_in_memory()` or a temp file. Do not query SQLite directly from tests.
- UI: render `<Providers api={fake}><MemoryRouter><AppRoutes/></MemoryRouter></Providers>` and act like a user (Testing Library roles and names). Fake the `Api` interface; never mock internal modules.
- The Tauri command layer has no tests of its own.

Before a new phase, agree the seams for it with the user first.

## Commands

- `pnpm install` then `pnpm tauri dev`: run the app
- `pnpm test`, `pnpm typecheck`, `pnpm lint`: frontend checks
- `cargo test -p projectdesk-core`: core tests (fast, no webview needed)
- `cargo clippy --workspace -- -D warnings`: Rust lint
- `pnpm tauri build`: installer for the current OS

## Definition of done

A phase is done when every acceptance criterion for it in `docs/SPEC.md` section 8 holds, all checks above pass, and the work is reviewed with the `code-review` skill.

## Agent skills

### Issue tracker

Issues live in GitHub Issues for `thuo-huynh/projectdesk`, one milestone per delivery phase. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default triage labels (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `CONTEXT.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
