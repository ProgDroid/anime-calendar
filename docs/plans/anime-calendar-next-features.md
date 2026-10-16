# anime-calendar — Next Features Task List

Extracted from the deep-dive audit plan (`deep-wondering-liskov.md`). Add notes as work begins on each item.

---

## Feature Backlog

| Status | Feature | Effort | Notes |
|--------|---------|--------|-------|
| ✅ Done | **Password reset flow** | Medium | Completed 2026-04-16 — `feat/password-reset` branch. lettre SMTP + SHA-256 token, anti-enumeration, 12 tests. |
| ✅ Done | **Email verification on register** | Medium | Completed 2026-04-16 — `feat/email-verification` branch. 21 commits. `email_verified_at` column (TIMESTAMP), `email_verification_tokens` table, `EmailVerificationMapper`, `POST /auth/verify-email` (issues auth cookie on success), `POST /auth/resend-verification` (always 200 — anti-enumeration), login blocks unverified (403), OAuth users auto-verified. Frontend: `VerifyEmailPendingPage`, `VerifyEmailConfirmPage`, `verifyEmail` store action, `/verify-email/pending` + `/verify-email` routes. |
| ✅ Done | **Refresh tokens** | Medium | Completed 2026-04-17 — `feature/refresh-tokens` branch. JWT TTL 24h → 30 min. `refresh_tokens` table (token_hash, expires_at, used_at). `RefreshTokenMapper` with `replace_token` (login/register/OAuth), `rotate_token` (refresh endpoint), `invalidate_all_for_user` (logout). `POST /auth/refresh` endpoint. `refresh_token` cookie scoped to `/api/auth/refresh`. Axios 401 interceptor with `_retried` guard. 8 new tests. ⚠️ Needs merge-conflict resolution with email-verification (register handler changed in both branches). |
| | **Episode-specific times** | High | Schema change — `airing_at` timestamp per item |
| | **Calendar sharing with permissions** | High | Multiple TODOs in `controllers/calendar.rs` |
| | **More OAuth providers** | Medium | GitHub, Discord |
| | **Admin/cache dashboard in UI** | Low–Medium | Backend metrics endpoints exist at `/cache/metrics`, `/cache/performance`, `/cache/health`, `/cache/stats`, `/cache/reset`, `/cache/flush`. **Before building the UI, lock down these endpoints so they are only accessible by the owner (me) — not publicly reachable. Add a role/admin check or a shared secret header checked in middleware.** |
| | **Bulk anime import** | Medium | Import from MAL/AniList list export |
| | **Search calendar by name** | Low | TODO in `controllers/calendar.rs` |
| | **Public/private calendar toggle** | Medium | TODO in `controllers/calendar.rs` |
| | **Calendar templates** | High | TODO in `controllers/calendar.rs` |

---

## Notes

- Check `docs/superpowers/plans/` for any in-progress implementation plans before starting a feature.
- After any backend DB schema change: regenerate `.sqlx/` and commit it (`cargo sqlx prepare --workspace`).
- After any new feature: update `docs/openapi.yaml` and add `#[utoipa::path]` annotations to keep the spec in sync.

---

## Learnings — Email Verification (2026-04-16)

**sqlx column types:** `TIMESTAMPTZ` maps to `DateTime<Utc>`, `TIMESTAMP` maps to `NaiveDateTime`. The rest of the `users` table uses `TIMESTAMP`, so new timestamp columns must also use `TIMESTAMP` to avoid type mismatches at compile time. Caught late because `.sqlx/` cache hid it until live DB was available.

**sqlx migrate checksum drift on dev DBs:** When older migrations have been applied from different versions of the files (checksums mismatch), `cargo sqlx migrate run` refuses to run ANY migration. Workaround: apply pending migration SQL directly using a temporary `sqlx::query()` Rust binary (no macros = no compile-time validation needed), then delete it. Don't bother updating `_sqlx_migrations` on a dev DB with already-broken tracking.

**Anti-enumeration in resend endpoints:** `resend_verification` must return 200 even when `replace_token` or `send_verification_email` fail internally — otherwise a 500 vs 200 diff leaks whether the email exists. Same principle applies to `forgot_password`. Log the error, fall through to the constant `ok()` response.

**`HttpResponse` is not Clone:** Can't bind `let ok = HttpResponse::Ok().json(...)` once and return it from multiple branches. Use a closure `let ok = || HttpResponse::Ok().json(...)` so each return site calls `ok()` to construct a fresh response.

**Saga pattern for cross-mapper atomicity:** `UserMapper` and `EmailVerificationMapper` each own their own pool — wrapping their operations in a single DB transaction would require architectural surgery. Instead, use a compensating action: if `replace_token` fails after `create_user`, call `delete_user` to prevent a stranded unverifiable user row.

**Worktree + node_modules:** git worktrees don't inherit gitignored files (`node_modules`). On Windows, `cmd /c mklink /J worktree/frontend/node_modules main/frontend/node_modules` creates a directory junction that shares the install without duplicating 300MB.

---

## Learnings — Refresh Tokens (2026-04-17)

**`replace_token` vs `rotate_token`:** Use `replace_token` (atomic DELETE+INSERT) at login/register/OAuth — cleans up all prior tokens, preventing accumulation from multiple logins. Use `rotate_token` (mark old `used_at`, INSERT new) at the refresh endpoint — preserves the audit trail so a replayed old token can be detected (it exists but has `used_at IS NOT NULL`).

**Refresh cookie path scoping:** Set `path("/api/auth/refresh")` on the `refresh_token` cookie so browsers only send it to that one endpoint. This minimises the CSRF surface area to a single route, rather than sending it with every API request.

**sqlx worktree migration conflict:** When a worktree was branched before some migrations were applied/modified in main, `cargo sqlx migrate run` rejects ALL migrations due to checksum mismatches — even the new pending one. Fix: apply the new migration's DDL directly (Python psycopg2 or psql), skipping the sqlx migration runner. Then `cargo sqlx prepare --workspace` works normally — it only needs the tables to exist, not a clean migration history.

**JwtSecret has a concrete `expose_secret()` method:** `JwtSecret` in `config/server.rs` has its own `.expose_secret() -> &str`. Do NOT import `use secrecy::ExposeSecret` when calling it — the import is unused and warns.

**Axios interceptor `_retried` guard:** Without `_retried = true` on the original request config, a `/auth/refresh` endpoint that itself returns 401 triggers infinite recursion in the interceptor. Use `window.location.href = '/login'` on refresh failure (not `router.push`) to avoid circular import between `api.ts` and the router.

**Multiple mappers in `#[sqlx::test]`:** When two mappers need the same pool, pass `pool.clone()` to the first and move `pool` into the second. `PgPool` clone is cheap (Arc).
