# Codebase Deep Dive — anime-calendar

## Context

Comprehensive audit of the full stack: Rust/Actix-Web backend, Vue 3 + TypeScript frontend, Redis/PostgreSQL infrastructure. Three parallel Explore agents covered backend code quality, frontend code quality, and architecture/config/deployment gaps.

**Legend**: ✅ Done | ❌ Outstanding

---

## 🔴 CRITICAL — Fix Before Any Production Use

### 1. ✅ Credentials on Disk (config.toml / database.toml)
- Confirmed: neither file was ever committed to git history. No rotation needed. 2026-04-10.

### 1b. ✅ Frontend config.toml Served Over HTTP
- Replaced runtime `fetch('/config.toml')` + `toml` npm dependency with Vite env vars.
- `VITE_API_BASE_URL` baked into axios `baseURL`; `VITE_GOOGLE_CLIENT_ID` bound to `GoogleLoginButton` `data-client_id`. `loadConfig` and `config` ref removed entirely.
- `frontend/.env.example` added as template; `.env`, `.env.local`, `.env.*.local` gitignored.
- `frontend/Dockerfile` accepts `ARG VITE_API_BASE_URL` + `ARG VITE_GOOGLE_CLIENT_ID`; `docker-compose.yml` passes them at build time.
- `frontend/src/env.d.ts` added for TypeScript type safety on `import.meta.env`. 2026-04-11.

### 2. ✅ No Rate Limiting
- Fixed: `actix-governor` added (60 req burst, 1 req/s per IP). Commit `805eb1f`.

### 3. ✅ CORS: `allow_any_origin()` + `allow_any_header()`
- Fixed: `allowed_origins: Vec<String>` in `ServerConfig`; default `http://localhost:5173`. Commit `4843483`.

### 4. Auth Tokens in localStorage
- `frontend/src/stores/auth.ts` stores JWT + user data in `localStorage`.
- ❌ **Fix**: httpOnly + SameSite=Strict cookies served by backend. High effort, not yet done.

### 5. No CI/CD, No Docker, No Health Check
- ✅ CI workflow added: `.github/workflows/ci.yml`. Three jobs: backend (Rust clippy/test/fmt, SQLX_OFFLINE=true), frontend (build/test/lint), OpenAPI validation (redocly). 2026-04-10.
- ✅ Docker added: multi-stage `Dockerfile` (cargo-chef, non-root appuser) + `frontend/Dockerfile` (node builder + nginx, non-root nginx user) + `frontend/nginx.conf` (SPA routing, asset caching). 2026-04-10.
- ✅ `docker-compose.yml` added: postgres (healthcheck + schema.sql init), redis, server, frontend. Config mounted via `config.docker.toml` + `database.docker.toml`. Templates: `*.docker.toml.dist`. 2026-04-10.

---

## 🟡 HIGH — Address Soon

### Backend

| Issue | Status | Detail |
|-------|--------|--------|
| N+1 queries | ✅ | Single JOIN + `ARRAY_AGG`. Commit `6156b17`. |
| `expect()`/`unwrap()` in prod paths | ✅ | Fixed in `83225e7`. |
| JWT secret as plain `String` | ✅ | Changed to `SecretString` (`secrecy` crate). `expose_secret()` at all call sites. 2026-04-10. |
| User enumeration on login | ✅ | Uniform 401 for both failure modes. Commit `4843483`. |
| `KEYS` pattern scan in Redis | ✅ | Replaced with `SCAN` cursor loop. Commit `fb2849b`. |
| `eprintln!` instead of `log::error!` | ✅ | All controllers fixed. Commit `6251bb4`. |
| Inconsistent error response format | ✅ | All variants return `{"error":"..."}` JSON. Commit `4843483`. |
| No email validation | ✅ | Added in `83225e7`. |
| Missing DB indexes | ✅ | Added in `83225e7`. |
| Calendar delete not atomic | ✅ | Wrapped in transaction. Commit `6251bb4`. |
| OAuth CSRF missing | ✅ | Not applicable. App uses Google ID token validation (not redirect/code flow) — the signed ID token is the proof of identity; no state parameter needed. Misleading TODO removed from `auth.ts`. 2026-04-10. |

### Frontend

| Issue | Status | Detail |
|-------|--------|--------|
| Settings fetch on every navigation | ✅ | `meta: { public: true }` skips `fetchSettings`. |
| SessionStorage write on every keystroke | ✅ | 1s debounce. Commit `6b9a113`. |
| `any` type usage | ✅ | `axios.isAxiosError()` guards + bare catches. Commit `a719472`. |
| No TypeScript strict mode | ✅ | `strict: true` inherited from `@vue/tsconfig/tsconfig.json` base; `noUncheckedIndexedAccess: true` also enabled. Build passes clean. Audit 2026-04-10. |
| No 404 route | ✅ | `NotFoundPage.vue` + catch-all route added. |
| `console.log` in production code | ✅ | All 15 occurrences removed. |
| Race condition in `fetchSettings` | ✅ | In-flight Promise guard in `userSettingsStore`. |
| `window.handleGoogleLogin` pollution | ✅ | `declare global { interface Window { handleGoogleLogin?: ... } }` + `onBeforeUnmount` cleanup. Auth test mock aligned to `{"error":"..."}` API format. 2026-04-10. |

---

## 🔵 MEDIUM — Tech Debt & Improvements

### Backend
| Issue | Status | Detail |
|-------|--------|--------|
| `NotImplemented` error variant | ✅ | Removed. Not present in `error.rs`. |
| Cache warming stubs | ✅ | Dead `warm_cache_*` stubs removed. Commit `fb2849b`. |
| `is_available()` always `true` | ✅ | Removed. Not present in `cache.rs`. |
| Scattered cache TTL constants | ✅ | Centralized to `CACHE_TTL_ITEM`, `CACHE_TTL_SEARCH`, `CACHE_TTL_CALENDAR`. Commit `83225e7`. |
| Config held in `app_data` with secrets | ✅ | `JwtSecret` newtype wraps `SecretString`; only auth handlers receive it via DI. `ServerConfig` no longer in `app_data`. 2026-04-10. |
| Anilist client timeout | ✅ | Explicit timeout added. Commit `83225e7`. |
| Export/get_calendar cache key collision | ✅ | Export now uses `generate_export_key` → `"export:{id}"`. `invalidate_calendar` clears all 3 keys. 2026-04-10. |
| Subscription cache not invalidated on PUT/DELETE | ✅ | `delete_calendar` returns token via `RETURNING`; both PUT and DELETE call `invalidate_subscription`. 2026-04-10. |

### Frontend
| Issue | Status | Detail |
|-------|--------|--------|
| Empty `catch {}` blocks | ✅ | Lines 101/180/280 set user-visible errors; lines 237/253 are intentionally silent (sessionStorage). Audit 2026-04-10. |
| Settings double-cache | ✅ | `logout()` now calls `invalidateSettingsCache()` — clears `user_settings` + `user_settings_timestamp` from localStorage. Prevents cross-user settings leak. 2026-04-10. |
| No image lazy loading | ✅ | `loading="lazy"` added to `MediaItemCard`. Commit `110abd0`. |
| `CalendarPage` too large | ✅ | Extracted `useCalendarSearch` (search state + handlers) and `useRecommendations` (ranking logic) to `composables/`. `loading` unified via `computed`. Script block reduced from 235 → ~135 lines. 2026-04-10. |

### Architecture
| Issue | Status | Detail |
|-------|--------|--------|
| No baseline schema file | ✅ | `schema.sql` added at repo root: all types, tables, constraints, indexes, and defaults. Reconstructs full DB without replaying migrations. 2026-04-10. |
| README.md is empty | ✅ | Full README written: overview, prerequisites, quick start, config reference, project structure, API table, dev commands. 2026-04-10. |
| No API documentation | ✅ | `docs/openapi.yaml` — OpenAPI 3.1 spec covering all 20 endpoints, request/response schemas, Bearer auth, error shapes. Validated by CI via `@redocly/cli`. 2026-04-10. |
| OpenAPI auto-generation via annotations | ✅ | `utoipa` 5 + `utoipa-swagger-ui` 9 added. All 20 handlers annotated with `#[utoipa::path]`; all request/response types derive `ToSchema`/`IntoParams`. Common crate types gated behind `features = ["utoipa"]`. Swagger UI at `/swagger-ui/`, JSON at `/api-docs/openapi.json`. `#[test] openapi_spec_generates_successfully` guards against panics. `server/src/openapi.rs` owns the `ApiDoc` struct. 2026-04-11. |
| No soft deletes | ✅ | `deleted_at TIMESTAMP NULL` added to `users` + `calendars`. Partial unique indexes replace UNIQUE constraints (allows email/token reuse after deletion). `delete_user` cascades soft-delete to all calendars in a transaction. `delete_calendar` soft-deletes only (keeps `calendar_items` as audit trail). All SELECT/UPDATE queries filter `deleted_at IS NULL`. Migration: `20260412000000_add_soft_deletes.sql`. `schema.sql` updated. **Note**: `.sqlx/` must be regenerated against live DB after migration. 2026-04-12. |

---

## 🟢 GOOD — What's Working Well

- **Mapper pattern**: DB logic isolated, controllers thin, DI via `web::Data<T>`
- **sqlx compile-time queries**: SQL type-checked at compile time
- **argon2 with correct parameters** for password hashing
- **i18n is complete**: `en.json` and `pt.json` in sync
- **Pinia store structure**: Composition API, proper async, clean separation
- **Component decomposition**: CalendarPage sub-components split under `components/calendar/`
- **ConfirmModal**: Native `confirm()` replaced with proper modal
- **JWT 24h expiry**: Reasonable token lifetime
- **Rust Edition 2024**: Valid since Rust 1.85

---

## 🚀 Next Features (Natural Progression)

| Feature | Effort | Notes |
|---------|--------|-------|
| **Password reset flow** | Medium | Email + token-based |
| **Email verification on register** | Medium | Blocks unverified accounts |
| **Refresh tokens** | Medium | Currently 24h JWT with no renewal |
| **Episode-specific times** | High | Schema change — `airing_at` timestamp per item |
| **Calendar sharing with permissions** | High | Multiple TODOs in `controllers/calendar.rs` |
| **More OAuth providers** | Medium | GitHub, Discord |
| **Admin/cache dashboard in UI** | Low–Medium | Backend metrics endpoints exist |
| **Bulk anime import** | Medium | Import from MAL/AniList list export |
| **Search calendar by name** | Low | TODO in controllers |
| **Public/private calendar toggle** | Medium | TODO in controllers |
| **Calendar templates** | High | TODO in controllers |

---

## Testing Tasks

### Backend (nearly zero coverage)
Extended `services/auth.rs` to 13 tests covering password hash/verify, strength validation, JWT round-trip, wrong secret, garbage input, sub string, expiry. Mapper/controller tests blocked on live DB + `.sqlx/` regeneration post-migration.

| Task | Status | Notes |
|------|--------|-------|
| `services/auth.rs` unit tests | ✅ | 13 tests: hash, validate, strength (6 branches), JWT round-trip, wrong secret, garbage, sub, expiry. 2026-04-13. |
| Mapper tests — `UserMapper` | ✅ | 10 tests: create (password + oauth), get by email/id, not-found cases, update fields, update password, soft-delete visibility, cascade to calendars. Uses `#[sqlx::test]`. 2026-04-13. |
| Mapper tests — `CalendarMapper` | ✅ | 12 tests: insert token length, get by id/token, wrong-user error, update name/language, item_ids round-trip, soft-delete visibility, subscription token returned, audit trail preserved, paginated count + deleted exclusion. Also fixed empty-items panic in `update_calendar_items`. Uses `#[sqlx::test]`. 2026-04-13. |
| Mapper tests — `UserSettingsMapper` | ✅ | 4 tests: default on no row, insert + fetch, upsert conflict, delete → default. Uses `#[sqlx::test]`. 2026-04-13. |
| Baseline migration | ✅ | `20260401000000_create_tables.sql` — CREATE types + tables + `pgcrypto` extension; needed by `#[sqlx::test]` which starts from a clean DB. 2026-04-13. |
| Auth middleware tests | ✅ | 5 tests: valid JWT, expired (exp=0), missing header, non-bearer scheme, wrong secret. 2026-04-13. |
| Controller integration tests — auth | ✅ | 11 tests: login (valid/wrong-password/unknown-email/oauth-user), register (success/dup-email/weak-pw/invalid-email/long-username), GET /user (valid-token/no-token). 2026-04-13. |
| Controller integration tests — calendar | ✅ | 11 tests: PUT /calendar (no-auth/empty-name/long-name), GET /calendars (paginated/no-auth/isolation), GET /calendars/{id} (no-auth/not-found), DELETE /calendars/{id} (own/not-found/no-auth). AniList-dependent paths excluded. Fixed RowNotFound→404 in get_calendar_by_id. 2026-04-15. |
| Controller integration tests — user | ✅ | 13 tests: GET /user/details (pw/oauth/no-token), PUT /user (success/long-name), POST /user/password (success/wrong/same/oauth), DELETE /user/{id} (own/other), GET+PUT /user/settings. Fixed `UserSettings` missing `#[serde(default)]` — production bug (frontend sends 4 fields, backend required 7). 2026-04-13. |
| Cache layer tests | ✅ | 24 tests: set/get/delete/exists/overwrite, TTL expiry (1 s), metrics (hit/miss/rate/reset), all invalidation helpers, SCAN loop (match/filter/empty), cached_response middleware. Also fixed production bug: invalidate_user_paged_calendars was calling DEL on a literal '*' key instead of SCAN-based invalidate_pattern. 2026-04-15. |

### Frontend
117 tests passing across 20 test files. All page-level, service, router guard, and error scenario tests written. Key patterns: shared pinia instance for store spy alignment, `pinia.state.value['auth']` pre-seeding, `data-testid` selectors for modal buttons, `button.btn-outline` over `.btn-outline` when RouterLink shares the class, `createMemoryHistory()` for router-param tests, `[data-testid="submit-btn"]` for CalendarSettingsForm (no `<form>` tag).

| Task | Status | Notes |
|------|--------|-------|
| `LoginPage.vue` tests | ✅ | Render, toggle register, clear error, POST /login, POST /register, error display, loading disable. `__tests__/LoginPage.spec.ts`. 2026-04-13. |
| `GoogleLoginButton.vue` tests | ✅ | `window.handleGoogleLogin` registered/cleaned, GSI elements rendered, oauthLogin callback, failure no-throw. `__tests__/GoogleLoginButton.spec.ts`. 2026-04-13. |
| `MyCalendarsPage.vue` tests | ✅ | Title, list, empty state, error, confirm modal opens, DELETE + reload, create/edit navigation. `__tests__/MyCalendarsPage.spec.ts`. 2026-04-13. |
| `UserDetailsPage.vue` tests | ✅ | Input value assertions (not `.text()`), error on fetch fail, edit form opens, PUT submit, password mismatch + too short, confirm modal, DELETE + redirect. `__tests__/UserDetailsPage.spec.ts`. 2026-04-13. |
| `UserSettingsPage.vue` tests | ✅ | Title, fetchSettings called, theme radios, language select options, save calls updateSettings+applySettings, error on fetch fail. `__tests__/UserSettingsPage.spec.ts`. 2026-04-13. |
| `applySettings.ts` service tests | ✅ | Sets `data-theme` light/dark, updates i18n locale, replaces existing attribute. `__tests__/applySettings.spec.ts`. 2026-04-13. |
| `toastService.ts` service tests | ✅ | Unique IDs, success/error/warning/info delegation, hide/hideAll no-throw, auto-hide timer, duration=0 sticky. `__tests__/toastService.spec.ts`. 2026-04-13. |
| `userSettingsService.ts` service tests | ✅ | Fetch + cache, return cached (<30min), re-fetch stale (>30min), re-fetch no timestamp, PUT /user/settings, localStorage update after PUT, invalidate removes both keys. `__tests__/userSettingsService.spec.ts`. 2026-04-13. |
| Auth flow integration tests | ✅ | 9 tests in routerGuard.spec.ts: unauthenticated redirect, authenticated-on-login redirect, public route skips fetchSettings, protected route calls fetchSettings + applySettings, null settings skips applySettings, fetchSettings called per navigation. 2026-04-15. |
| Error scenario tests | ✅ | 6 tests in errorScenarios.spec.ts: UserDetailsPage 401→specific message / 500→generic (isAxiosError branch), CalendarPage 404+500 load failures, CalendarPage PUT failure, MyCalendarsPage DELETE failure. 2026-04-15. |
