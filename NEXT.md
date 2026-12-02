# NEXT

## Where we are
The app is feature-complete and not yet deployed. On 2026-12-02 the build and tooling got
tightened: CI now fails on any clippy warning, Rust is pinned to 1.100.1, about 40 new security
advisories were cleared (dependency updates plus utoipa 5→6), and open work now lives in Beads
(28 issues). The next real step is the deploy lane, and buying the domain blocks most of it.

## How to run
- Backend: `AWS_LC_SYS_PREBUILT_NASM=1 cargo build` (rustup fetches Rust 1.100.1 on first use).
- Backend tests need Postgres and Redis: the throwaway-container recipe is in the memory note
  "Backend tests need PG + Redis" (`.claude/memory/project_backend_test_infra_redis.md`).
- The CI lint gate: `cargo clippy --workspace --all-targets -- -D warnings`.
- Frontend: `cd frontend && npm run dev`; tests `npm run test:unit -- --run`.
- Open work: `bd ready` lists what is unblocked; `bd show <id>` gives each issue's evidence.

## How it behaves
Nothing user-facing changed. The API docs at `/swagger-ui/` now give every response a short
description ("OK", "Not Found") where they used to be blank.

## Try this
- `bd ready`: 18 issues are unblocked; the deploy lane hangs off "Buy the domain"
  (`animecalendar-i4f`).
- Skim `docs/parking-lot.md`: 10 feature ideas parked there instead of becoming issues.

## Things you might notice
- **The Redis test default is now `127.0.0.1:6379`**, not your home server. To run the tests
  against it as before, set `REDIS_HOST` and `REDIS_PORT` (it was host `aegyptvault.local`,
  port 2435).
- Every commit now runs a gitleaks secret scan in the pre-commit hook ("no leaks found").
- Your `user_*` memories and `.claude/settings.local.json` stay on disk but are no longer
  committed (the repo is public).

## Tell me if
- The 27 seeded issues, their priorities and blockers match how you see the work.
- Anything in the parking lot deserves to be an issue now.
- CI misbehaves again on the frontend unit job. It is green on `562a0af` (all five jobs); the run
  before it failed with every test passing, on a race in one spec that left an async component
  loading after the test ended. That commit fixes it; a similar spec would fail the same way.

## Housekeeping
- **Rotate the dev Postgres password.** It sat in committed memory notes, so it is in the public
  history even though HEAD is clean now.

## Known rough edges
- Two security advisories are knowingly ignored: `cookie` (affects a feature we do not use) and
  `chrono` (unmaintained; `animecalendar-bkf` tracks replacing it). Details in AUDIT.md CD-14/15.
- An empty calendar may return 404 from two endpoints; not reproduced yet
  (`animecalendar-j9c`).

## Feedback log
_Your answers to the session-start question, dated, newest first._
