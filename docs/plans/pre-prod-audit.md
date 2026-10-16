# Pre-Production Audit — anime-calendar

Severity scale: **🔴 Critical** (fix before any production traffic), **🟠 High** (fix before launch), **🟡 Medium** (fix within first sprint), **🟢 Low** (polish).

★ Insight ─────────────────────────────────────

- I ordered findings by **blast radius × likelihood**, not gut-feel severity. A silent data-wipe endpoint on an unauthenticated route beats a leaked email every time — the former can end your weekend, the latter usually costs a phishing cycle.

- I also leaned on a principle worth internalising for Rust web work: **auth is a type, not a convention**. When `Claims` is absent from a handler signature, the compiler cannot save you. Several of the findings below are instances of exactly this slip.

- For a Rust/Actix stack, the good news is that `sqlx::query!` and strong typing already eliminate whole bug classes (SQL injection, parse errors). The remaining risks cluster in the seams: route registration, CORS, and HTTP-level contracts.

─────────────────────────────────────────────────

---

## 🔴 Critical

### C1. Cache admin endpoints are **completely unauthenticated**

`server/src/controllers/cache_metrics.rs` + `server/src/server.rs:137-142`

All six endpoints have handler signature `(cache: web::Data<Cache>)` — no `Claims`, no auth middleware, no route scope guarding them. Confirmed on every handler:

```rust
#[actix_web::get("/cache/metrics")]

pub async fn get_cache_metrics(cache: web::Data<Cache>) -> Result<HttpResponse> { ... }

// ...same signature on /cache/performance, /cache/health, /cache/stats, /cache/reset, /cache/flush
```

Three endpoints make this **immediately exploitable by any anonymous Internet user**:

| Endpoint            | Method  | Effect                                                                                                                                        |
| ------------------- | ------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| `GET /cache/flush`  | GET (!) | `cache.invalidate_pattern("*")` — wipes all Redis keys. GET means it's CSRF-vulnerable, crawlable, and can be triggered by a `<img src>` tag. |
| `POST /cache/reset` | POST    | Zeroes metrics so you're blind to the abuse.                                                                                                  |
| `GET /cache/stats`  | GET     | Returns `keys: [...]` — the full key list. Keys like `user_settings:42`, `calendar:items:99` leak internal user IDs and resource IDs.         |

**Remediation (mandatory before launch):**

1. Wrap these routes in an admin-only scope:

```rust
  .service(
      web::scope("/cache")
         .wrap(HttpAuthentication::bearer(admin_validator))
         .service(cache_metrics::flush_cache)
         // ...
         )
```

or drop them entirely and expose metrics only via Prometheus on a private port.

1. Convert `/cache/flush` to `POST` regardless — GET-for-mutation is a bug, not a style choice.

2. Remove `"keys": keys` from `/cache/stats` — the cache size count is enough.

---

### C2. CORS fails open when `allowed_origins` is empty

`server/src/server.rs:76-89`

```rust

let cors = if allowed_origins.is_empty() {

&#x20;   Cors::default().allow_any_origin().allow_any_method().allow_any_header()

} else { ... supports_credentials() ... };

```

If the ops team ships a `config.toml` without `allowed_origins` (typo, missed copy, stale dist template), the server silently becomes cross-origin-open with `allow_any_origin`. Combined with httpOnly cookies, browsers won't send credentials cross-origin — but the policy weakens every non-credential request and is a **fail-open default**. Prefer fail-closed.

**Remediation:** `if allowed_origins.is_empty() { panic!("allowed_origins must be configured") }` — or return `Error::Config`. Startup-time refusal is cheap; silent misconfiguration in prod is expensive.

---

## 🟠 High

### H1. Register endpoint leaks email existence

`server/src/controllers/auth.rs:198-200`

```rust

if (db.get_user_by_email(&user_data.email).await).is_ok() {

&#x20;   return Error::UserAlreadyExists.error_response();  // 400

}

```

An attacker can enumerate your user base by hitting `POST /auth/register` — registered email → 400, new email → 200. This silently undoes the enumeration protection you correctly implemented on `/auth/login` and `/auth/forgot-password`.

**Remediation:** Return the same generic success shape as forgot-password. On duplicate email, resend the verification email (idempotent) or silently no-op. Pair with rate limiting per email (you already have per-IP via actix-governor).

### H2. Refresh-token reuse does not kill the active family

`server/src/controllers/refresh.rs` + `server/src/mappers/refresh_token.rs`

On rotation, `rotate_token` marks the old row `used_at = NOW()` and issues a new one. Good. But when a **used token is replayed** (theft indicator), the handler just returns 401 — it does not invalidate the currently-active refresh token. So if an attacker steals a refresh token and uses it before the victim, the victim's next rotation fails (401) but the attacker's fresh token remains valid.

**Remediation:** When `find_valid_token` fails but the hash matches a row that has `used_at IS NOT NULL`, call `invalidate_all_for_user(user_id)` and force re-login for the whole family. This is the standard OAuth2 refresh-token-theft mitigation (RFC 6819 §5.2.2.3).

### H3. Password change does not revoke refresh tokens

`server/src/controllers/user.rs` (`update_password`)

After `PUT /user/password` succeeds, existing refresh cookies on other devices remain valid. A user who changes their password because they suspect compromise is not actually logged out elsewhere.

**Remediation:** Call `refresh_token_mapper.invalidate_all_for_user(user_id)` inside `update_password`, after the password update succeeds, in the same transaction if possible. Same treatment for `reset_password`.

### H4. Reset password flow has identical gap

`server/src/controllers/password_reset.rs` (`reset_password`)

The `complete_reset` mapper call is transactional, but refresh tokens are **not** invalidated. Someone resetting their password after a phishing incident still has live sessions on the attacker's device.

**Remediation:** Extend `complete_reset` to also clear rows from `refresh_tokens WHERE user_id = $1` inside the same transaction.

---

## 🟡 Medium

### M1. Swagger UI exposed unconditionally

`server/src/server.rs:92-95`

```rust

.service(SwaggerUi::new("/swagger-ui/{_:.*}").url("/api-docs/openapi.json", ApiDoc::openapi()))

```

Not a vulnerability on its own, but advertises your full surface area including auth endpoints and cache endpoints, which aids reconnaissance. Hide behind a config flag.

**Remediation:** `if config.enable_docs { app.service(SwaggerUi::new(...)) }` and set `enable_docs = false` in production `config.toml`.

### M2. `forgot-password` breaks its own always-200 contract on internal errors

`server/src/controllers/password_reset.rs:75-86`

```rust

if let Err(e) = token_mapper.create_token(...).await {

&#x20;   return e.error_response();        // <-- 500, not 200

}

if let Err(e) = email_service.send_password_reset(...).await {

&#x20;   return e.error_response();        // <-- 500, not 200

}

```

An attacker can still distinguish "known email that triggers SMTP" from "unknown email that short-circuits" by timing, but more importantly a real 500 here reveals that the email exists. Your `resend_verification` handler already has the correct pattern (the `let ok = || ...` closure — keep doing that, per your own memory `feedback_anti_enumeration_always_200`).

**Remediation:** Mirror the `resend_verification` pattern: `let ok = || HttpResponse::Ok().json(MessageResponse { ... });` — log errors, return `ok()`.

### M3. Calendar `items` array is unbounded → DoS

`server/src/controllers/calendar.rs` (`put` handler) + `mappers/calendar.rs:294-313`

`CalendarRequest.items: Vec<Item>` has no length cap. A single `PUT /calendar` with a million items triggers:

- JSON parse with high allocation

- A `QueryBuilder` INSERT with a million bound params — Postgres caps at 65k

- A million-row calendar in the DB if some path bypasses that

Combined with `actix-governor` burst of 60, a single authenticated user can issue ~60 huge payloads/min before rate-limiting kicks in.

**Remediation:** Cap `items.len()` at something sane (e.g. 2000) early in the handler. Also add `actix-web::web::JsonConfig::default().limit(1_048_576)` (1 MB) globally — currently you have no body size limit.

### M4. `subscription_token` leaks into access logs

`server/src/server.rs:97` — `Logger::default()` logs full request URLs including query strings.

`GET /calendars/subscription/{token}` is a bearer-ish URL. If logs leak (shared log shipper, SIEM, dev console screenshot), the token is exposed and the feed becomes world-readable.

**Remediation:** Either (a) switch to `Logger::new("%a %r %s %b %T")` with a path-masking format that strips `/subscription/...`, or (b) move the token into a header or short-lived signed URL.

### M5. `update_user` username length counted in bytes, not graphemes

`server/src/controllers/user.rs` — `if username.len() > 50`

Rust `str::len()` returns byte count. A user with 50 emoji passes, but a user with 51 ASCII fails — inconsistent behaviour and potential for storing very-long usernames (up to 200 bytes).

**Remediation:** `username.chars().count() > 50` (or `.graphemes(true).count()` with the `unicode-segmentation` crate for correctness on combined characters).

### M6. Settings endpoints parse `claims.sub` instead of going through `UserMapper`

`server/src/controllers/user.rs` (`get_user_settings`, `update_user_settings`)

These controllers use `claims.sub.parse::<i32>()` directly, bypassing the existence check that other handlers do via `UserMapper`. If a JWT is issued to a user who was later hard-deleted, the settings endpoints still work. Minor because hard-deletion isn't the current model, but inconsistent.

**Remediation:** Thread all user-id extractions through a single helper (`fn resolve_user_id(claims) -> ServerResult<i32>`) — easier audit and lets you plug in a "user still active" check later.

### M7. Calendar export treats empty calendar as 404

`server/src/controllers/calendar.rs` (`export`)

If a user creates a calendar and removes all items, `/calendars/:id/export` returns 404, implying the calendar doesn't exist. Semantically wrong and confusing for legitimate users.

**Remediation:** Return 200 with an empty VCALENDAR body.

---

## 🟢 Low

### L1. `Claims` missing `iss` and `aud`

`server/src/middleware/auth.rs` — Claims struct is `{ sub, exp }`.

Not a vulnerability today, but if you ever run multiple services sharing a secret, or introduce a second token type, an issuer/audience check is your compile-time-enforced firewall. Add now; cheap.

### L2. Hand-rolled email validator

`server/src/services/auth.rs` — `is_valid_email`

Bugs here are usually cosmetic (reject legitimate addresses, accept obvious invalids) but it's tech debt. Use `email_address` or `validator` crate.

### L3. 404 catch-all route does not declare `public: true`

`frontend/src/router/index.ts:81-84`

Lands on NotFoundPage but the router guard then tries `fetchSettings()` (the absence of `meta.public`). Unauthenticated 404s will quietly trigger a 401 on `/user/settings` in the background. Annoying in logs, not dangerous.

### L4. No Content-Security-Policy header

No middleware sets CSP, HSTS, or X-Frame-Options. If you're going to terminate TLS at a reverse proxy (nginx), set them there; if actix is the edge, add `actix-web-lab::middleware::from_fn` with a tiny header injector.

### L5. `JwtSecret::Default` uses empty string

`server/src/config/server.rs:51`

`Default` returns `SecretString::from("")`. Not reachable in normal startup (config requires the field), but a refactor that inadvertently calls `..Default::default()` would silently ship an empty signing key. Prefer removing the `Default` impl or making it `unreachable!()`.

---

## Positives worth preserving

It's worth naming what's already solid — so you don't regress it:

| Area                              | Status                                                                                                                                                                           |

| --------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |

| SQL injection                     | **Immune**. Every query uses `sqlx::query!` / `query_as!` / `query_scalar!` macros — compile-time verified, parameterised.                                                       |

| Ownership checks on calendar CRUD | **Correct**. Every `get/update/delete` includes `WHERE ... AND user_id = $N` in SQL (not just application filter). Dedicated test `get_calendar_by_id_wrong_user_returns_error`. |

| Transaction discipline            | **Correct**. Multi-table mutations (`update_calendar_items`, `rotate_token`, `complete_reset`) use `begin()` with explicit `rollback()` on error and `commit()` at the end.      |

| Argon2 params                     | **OWASP-compliant**. `Params::default()` → m=19MB, t=2, p=1.                                                                                                                     |

| Login enumeration                 | **Prevented**. All auth failure paths return `Error::Unauthorised`.                                                                                                              |

| Redis `SCAN` vs `KEYS`            | **Correct**. Cursor loop used; no blocking `KEYS`.                                                                                                                               |

| Cookie contract                   | **Solid**. httpOnly + SameSite=Strict + path-scoped refresh cookie + configurable `secure`.                                                                                      |

| Frontend XSS surface              | **Clean**. Zero `v-html` usages across `frontend/src`.                                                                                                                           |

| Unwrap audit                      | **Clean**. All production `unwrap()`/`expect()` calls are either startup-time (fail-fast), post-check safe (`anilist.rs` unwraps after `media_id.as_ref()?`), or in test code.   |

| Dependency freshness              | **Current**. sqlx 0.8, actix-web 4.11, jsonwebtoken 10.2, utoipa 5, argon2 0.5 — no stale majors.                                                                                |

| Test coverage                     | **Strong**. ~258 tests per your memory; saw good coverage on mapper ownership, token rotation, cache invalidation trilogy, and anti-enumeration paths.                           |

---

## Pre-launch checklist (in order)

Do these before opening the firewall:

1. **C1** — Lock down `/cache/*` (or delete it). 30-minute fix.

2. **C2** — Fail-closed on empty `allowed_origins`. 5-minute fix.

3. **H1** — Register endpoint always-200. 15 minutes.

4. **H2** — Refresh-token family invalidation on reuse. 45 minutes + a test.

5. **H3 + H4** — Wipe refresh tokens on password change/reset. 30 minutes.

6. **M1** — Gate Swagger UI behind config flag. 10 minutes.

7. **M2** — Fix forgot-password anti-enumeration gap. 10 minutes.

8. **M3** — Cap `items.len()` + global JSON body limit. 15 minutes.

9. **M4** — Mask subscription token in access logs. 15 minutes.

10. **L4** — CSP/HSTS/X-Frame-Options headers (at whichever layer terminates TLS).

Everything else can be a first-sprint follow-up.
