# ProjectDesk

Local-first desktop project management for IT outsourcing projects: tasks, members, sprints with burndown, a Gantt timeline, a team planner, and two-way sync with an Excel workbook. Built with Tauri 2, Rust and React.

![Overview](docs/design/01-overview.png)

## Status

Phase 1 of 7 (foundation) is in place: the Rust data core with migrations and a sample project, and the app shell with navigation, the project overview header and light/dark themes. See `docs/SPEC.md` section 8 for the plan.

## Run it

Requirements: Node 20+, pnpm 10, Rust stable, and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS.

```bash
pnpm install
pnpm tauri dev
```

On first launch the app creates `projectdesk.db` in its data folder and seeds the sample project "Mobile Banking · Release 1.0" for client ABC Bank, the same data as `docs/samples/MobileBanking-ABC.xlsx`.

## Checks

```bash
pnpm test && pnpm typecheck && pnpm lint
cargo test -p projectdesk-core
```

## Docs

- `docs/SPEC.md`: the full spec and delivery plan
- `CONTEXT.md`: domain vocabulary
- `docs/adr/`: architecture decisions
- `docs/design/`: mockups of the seven main screens
- `docs/samples/`: the sample synced Excel workbook, and `scripts/sample-excel/` to regenerate it
