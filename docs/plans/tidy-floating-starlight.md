# Calendar Subscription Links Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add per-calendar subscription tokens so users can paste a URL into Google Calendar (or any iCal-compatible app) and receive a live, auto-updating feed without re-exporting.

**Architecture:** Each calendar gets a cryptographically secure 43-char alphanumeric token (≈256 bits entropy) stored in the DB. A new public endpoint `GET /calendars/subscribe/{token}` returns the iCal feed inline (no auth header needed). The authenticated `GET /calendars` listing returns the token to the calendar owner, who copies the URL via a frontend button.

**Tech Stack:** Rust/Actix-Web (rand 0.9), sqlx (PostgreSQL), Vue 3 + TypeScript, vue-i18n

---

## File Map

| Action | Path |
|--------|------|
| Create | `migrations/20260408000000_add_subscription_token.sql` |
| Modify | `server/Cargo.toml` |
| Modify | `server/src/entity/calendar.rs` |
| Modify | `server/src/mappers/calendar.rs` |
| Modify | `server/src/controllers/calendar.rs` |
| Modify | `server/src/server.rs` |
| Modify | `frontend/src/types/calendar.ts` |
| Modify | `frontend/src/locales/en.json` |
| Modify | `frontend/src/locales/pt.json` |
| Modify | `frontend/src/components/MyCalendarsPage.vue` |

---

## Task 1: SQL Migration

**Files:**
- Create: `migrations/20260408000000_add_subscription_token.sql`

- [ ] **Step 1: Create migrations directory and migration file**

```sql
-- migrations/20260408000000_add_subscription_token.sql
ALTER TABLE calendars
    ADD COLUMN subscription_token TEXT NOT NULL DEFAULT '';

-- Backfill existing rows with unique tokens using PostgreSQL's built-in randomness.
-- encode(gen_random_bytes(32), 'hex') produces a 64-char hex string (256 bits).
UPDATE calendars
SET subscription_token = encode(gen_random_bytes(32), 'hex')
WHERE subscription_token = '';

ALTER TABLE calendars
    ALTER COLUMN subscription_token SET DEFAULT encode(gen_random_bytes(32), 'hex'),
    ADD CONSTRAINT calendars_subscription_token_unique UNIQUE (subscription_token);
```

> **Note:** `gen_random_bytes` is available in PostgreSQL 13+ without any extension.
> For older versions, enable pgcrypto: `CREATE EXTENSION IF NOT EXISTS pgcrypto;`

- [ ] **Step 2: Apply the migration to your development database**

```bash
psql -U <user> -d <dbname> -f migrations/20260408000000_add_subscription_token.sql
```

Expected: `ALTER TABLE`, `UPDATE N`, `ALTER TABLE`

- [ ] **Step 3: Verify column exists**

```bash
psql -U <user> -d <dbname> -c "\d calendars"
```

Expected: `subscription_token | text | not null` in the output.

---

## Task 2: Add rand crate

**Files:**
- Modify: `server/Cargo.toml`

- [ ] **Step 1: Add rand dependency**

In `server/Cargo.toml`, add after the `redis` line:

```toml
rand = "0.9"
```

- [ ] **Step 2: Verify it compiles**

```bash
cd server && cargo check 2>&1 | head -20
```

Expected: no errors (warnings about unused import are fine at this stage).

---

## Task 3: Update Calendar Entity

**Files:**
- Modify: `server/src/entity/calendar.rs`

- [ ] **Step 1: Add subscription_token field to Calendar struct**

Replace the `Calendar` struct (lines 32-42) with:

```rust
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Calendar {
    #[serde(default)]
    pub id: i32,
    pub item_ids: Vec<i32>,
    pub language: Language,
    pub name: String,
    pub subscription_token: String,
    pub user_id: i32,
    pub created_at: chrono::NaiveDateTime,
    pub updated_at: chrono::NaiveDateTime,
}
```

- [ ] **Step 2: Verify it compiles**

```bash
cd server && cargo check 2>&1 | grep "^error"
```

Expected: errors mentioning `subscription_token` missing in struct constructors (we'll fix these in Task 4). No other errors.

---

## Task 4: Update CalendarMapper

**Files:**
- Modify: `server/src/mappers/calendar.rs`

This task has four parts: add imports, add a token generator function, update all struct constructors to include `subscription_token`, and add `get_calendar_by_token`.

- [ ] **Step 1: Add rand import at the top of the file**

Add to the existing `use` block at the top of `server/src/mappers/calendar.rs`:

```rust
use rand::{distributions::Alphanumeric, Rng};
```

- [ ] **Step 2: Add token generator function (private)**

Add after the `impl CalendarMapper {` opening (before `pub async fn new`):

```rust
fn generate_subscription_token() -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(43)
        .map(char::from)
        .collect()
}
```

- [ ] **Step 3: Update get_calendar_by_id query and constructor**

Replace the entire `get_calendar_by_id` method (lines 26-59) with:

```rust
/// # Errors
/// Returns an error if the query fails
pub async fn get_calendar_by_id(&self, id: i32, user_id: i32) -> ServerResult<Calendar> {
    let calendar = sqlx::query!(
        "SELECT
            id,
            language as \"language: Language\",
            name,
            subscription_token,
            user_id,
            created_at,
            updated_at FROM calendars WHERE id = $1 AND user_id = $2",
        id,
        user_id
    )
    .fetch_one(&self.db.pool)
    .await?;

    let item_ids: Vec<i32> = sqlx::query_scalar!(
        "SELECT item_id FROM calendar_items WHERE calendar_id = $1",
        id
    )
    .fetch_all(&self.db.pool)
    .await?;

    Ok(Calendar {
        id: calendar.id,
        name: calendar.name,
        item_ids,
        language: calendar.language,
        subscription_token: calendar.subscription_token,
        user_id: calendar.user_id,
        created_at: calendar.created_at,
        updated_at: calendar.updated_at,
    })
}
```

- [ ] **Step 4: Update get_calendars_by_user_paginated query and constructors**

Replace the SQL in `get_calendars_by_user_paginated` (the `query_as!` call around lines 85-99) with:

```rust
let calendars: Vec<Calendar> = sqlx::query_as!(
    Calendar,
    "SELECT
        id,
        ARRAY[]::INTEGER[] as \"item_ids!\",
        language as \"language: Language\",
        name,
        subscription_token,
        user_id,
        created_at,
        updated_at FROM calendars WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3",
    user_id,
    page_size as i64,
    ((page - 1) * page_size) as i64
)
.fetch_all(&self.db.pool)
.await?;
```

And update the struct constructor inside the loop (lines 112-120) to add `subscription_token`:

```rust
result.push(Calendar {
    id: calendar_entity.id,
    name: calendar_entity.name,
    item_ids,
    language: calendar_entity.language,
    subscription_token: calendar_entity.subscription_token,
    user_id: calendar_entity.user_id,
    created_at: calendar_entity.created_at,
    updated_at: calendar_entity.updated_at,
});
```

- [ ] **Step 5: Update insert_calendar to generate and insert token**

Replace the `INSERT` query and constructor in `insert_calendar` (lines 138-161) with:

```rust
/// # Errors
/// Returns an error if the query fails
pub async fn insert_calendar(&self, calendar: Calendar) -> ServerResult<Calendar> {
    let token = Self::generate_subscription_token();
    let inserted_calendar = sqlx::query!(
        "INSERT INTO calendars (name, language, user_id, subscription_token) VALUES ($1, $2, $3, $4) RETURNING id, name, language as \"language: Language\", subscription_token, user_id, created_at, updated_at",
        calendar.name,
        calendar.language as Language,
        calendar.user_id,
        token,
    )
    .fetch_one(&self.db.pool)
    .await?;

    self.update_calendar_items(inserted_calendar.id, calendar.item_ids.clone())
        .await?;

    Ok(Calendar {
        id: inserted_calendar.id,
        name: inserted_calendar.name,
        item_ids: calendar.item_ids,
        language: inserted_calendar.language,
        subscription_token: inserted_calendar.subscription_token,
        user_id: inserted_calendar.user_id,
        created_at: inserted_calendar.created_at,
        updated_at: inserted_calendar.updated_at,
    })
}
```

- [ ] **Step 6: Update update_calendar to preserve token**

Replace the UPDATE query and constructor in `update_calendar` (lines 166-190) with:

```rust
/// # Errors
/// Returns an error if the query fails.
pub async fn update_calendar(&self, calendar: Calendar) -> ServerResult<Calendar> {
    let updated_calendar = sqlx::query!(
        "UPDATE calendars SET name = $1, language = $2, updated_at = CURRENT_TIMESTAMP WHERE id = $3 AND user_id = $4 RETURNING id, name, language as \"language: Language\", subscription_token, user_id, created_at, updated_at",
        calendar.name,
        calendar.language as Language,
        calendar.id,
        calendar.user_id,
    )
    .fetch_one(&self.db.pool)
    .await?;

    self.update_calendar_items(updated_calendar.id, calendar.item_ids.clone())
        .await?;

    Ok(Calendar {
        id: updated_calendar.id,
        name: updated_calendar.name,
        item_ids: calendar.item_ids,
        language: updated_calendar.language,
        subscription_token: updated_calendar.subscription_token,
        user_id: updated_calendar.user_id,
        created_at: updated_calendar.created_at,
        updated_at: updated_calendar.updated_at,
    })
}
```

- [ ] **Step 7: Add get_calendar_by_token method**

Add this new method before the `delete_calendar` method:

```rust
/// # Errors
/// Returns an error if the query fails or the token is not found
pub async fn get_calendar_by_token(&self, token: &str) -> ServerResult<Calendar> {
    let calendar = sqlx::query!(
        "SELECT
            id,
            language as \"language: Language\",
            name,
            subscription_token,
            user_id,
            created_at,
            updated_at FROM calendars WHERE subscription_token = $1",
        token
    )
    .fetch_one(&self.db.pool)
    .await?;

    let item_ids: Vec<i32> = sqlx::query_scalar!(
        "SELECT item_id FROM calendar_items WHERE calendar_id = $1",
        calendar.id
    )
    .fetch_all(&self.db.pool)
    .await?;

    Ok(Calendar {
        id: calendar.id,
        name: calendar.name,
        item_ids,
        language: calendar.language,
        subscription_token: calendar.subscription_token,
        user_id: calendar.user_id,
        created_at: calendar.created_at,
        updated_at: calendar.updated_at,
    })
}
```

- [ ] **Step 8: Verify the full file compiles**

```bash
cd server && cargo check 2>&1 | grep "^error"
```

Expected: no output (no errors).

---

## Task 5: Add subscribe_feed controller endpoint

**Files:**
- Modify: `server/src/controllers/calendar.rs`

The new endpoint is public (no `Claims` parameter), looks up the calendar by token, and returns the iCal inline (not as an attachment, so calendar apps can subscribe rather than download).

- [ ] **Step 1: Add the subscribe_feed handler**

Add this function after the `export` handler (after line 170) in `server/src/controllers/calendar.rs`:

```rust
#[get("/calendars/subscribe/{token}")]
async fn subscribe_feed(
    calendar_mapper: web::Data<CalendarMapper>,
    anilist: web::Data<Anilist>,
    cache: web::Data<Cache>,
    token: web::Path<String>,
) -> HttpResponse {
    match calendar_mapper.get_calendar_by_token(&token).await {
        Ok(calendar_data) => {
            let item_ids: Vec<Id> = calendar_data
                .item_ids
                .iter()
                .filter_map(|id| Id::new(i64::from(*id)))
                .collect();

            let items = anilist.get_items(item_ids).await;

            if items.is_empty() {
                return Error::NotFound.error_response();
            }

            let Some(id) = Id::new(calendar_data.id.into()) else {
                return Error::NotFound.error_response();
            };

            let calendar = Calendar {
                id: id.clone(),
                items,
                language: calendar_data.language.to_common_language(),
                name: calendar_data.name,
                created_at: calendar_data.created_at,
                updated_at: calendar_data.updated_at,
            };

            let file = generate_calendar_export(&calendar);

            let cache_key = format!("subscribe:{}", token.as_str());
            let cache_ttl = 3600; // 1 hour

            match cache
                .cached_response(&cache_key, cache_ttl, || async { Ok(format!("{file}")) })
                .await
            {
                Ok(cached_file) => {
                    return HttpResponse::Ok()
                        .append_header(("Content-Type", "text/calendar; charset=utf-8"))
                        .body(cached_file);
                }
                Err(e) => {
                    eprintln!("Cache error: {e:?}");
                }
            }

            HttpResponse::Ok()
                .append_header(("Content-Type", "text/calendar; charset=utf-8"))
                .body(format!("{file}"))
        }
        Err(e) => e.error_response(),
    }
}
```

- [ ] **Step 2: Expose subscribe_feed in the module**

The function uses `#[get(...)]` so it is already pub by the macro, but verify by checking that `subscribe_feed` is accessible (no `pub` keyword needed - actix macros handle it).

- [ ] **Step 3: Verify compilation**

```bash
cd server && cargo check 2>&1 | grep "^error"
```

Expected: no output.

---

## Task 6: Register the new route

**Files:**
- Modify: `server/src/server.rs`

- [ ] **Step 1: Add subscribe_feed to the controllers import and service list**

In `server/src/server.rs`, add `.service(calendar::subscribe_feed)` after `.service(calendar::export)` (line 71):

```rust
.service(calendar::export)
.service(calendar::subscribe_feed)   // <-- add this line
.service(calendar::put)
```

- [ ] **Step 2: Build and run to verify no runtime panics**

```bash
cd server && AWS_LC_SYS_PREBUILT_NASM=1 cargo build 2>&1 | grep "^error"
```

Expected: no output.

---

## Task 7: Update frontend types

**Files:**
- Modify: `frontend/src/types/calendar.ts`

- [ ] **Step 1: Add subscription_token to PageCalendar interface**

Replace the `PageCalendar` interface in `frontend/src/types/calendar.ts` with:

```typescript
export interface PageCalendar {
  id: number;
  item_count: number;
  name: string;
  subscription_token: string;
  created_at: string;
  updated_at: string;
}
```

---

## Task 8: Update backend PageCalendar serialization

**Files:**
- Modify: `server/src/controllers/calendar.rs`

The `PageCalendar` struct (line 248-255) and `get_calendars` handler need to include the token.

- [ ] **Step 1: Add subscription_token to PageCalendar struct**

Replace the `PageCalendar` struct definition (lines 248-255) with:

```rust
#[derive(Serialize, Deserialize, Clone)]
struct PageCalendar {
    pub id: Id,
    pub item_count: usize,
    pub name: String,
    pub subscription_token: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}
```

- [ ] **Step 2: Update the PageCalendar constructor in get_calendars**

In `get_calendars` (around line 295-304), update the `results.push(...)` block to include `subscription_token`:

```rust
results.push(PageCalendar {
    id,
    item_count: calendar.item_ids.len(),
    name: calendar.name,
    subscription_token: calendar.subscription_token,
    created_at: calendar.created_at,
    updated_at: calendar.updated_at,
});
```

- [ ] **Step 3: Verify**

```bash
cd server && cargo check 2>&1 | grep "^error"
```

Expected: no output.

---

## Task 9: Add i18n keys

**Files:**
- Modify: `frontend/src/locales/en.json`
- Modify: `frontend/src/locales/pt.json`

- [ ] **Step 1: Add keys to en.json**

In `frontend/src/locales/en.json`, inside the `"calendars"` object, add after `"exportFailed"`:

```json
"copyLink": "Copy Subscription Link",
"linkCopied": "Subscription link copied to clipboard!"
```

- [ ] **Step 2: Add keys to pt.json**

In `frontend/src/locales/pt.json`, inside the `"calendars"` object, add after `"exportFailed"` (check the pt.json for the exact existing key name):

```json
"copyLink": "Copiar Link de Assinatura",
"linkCopied": "Link de assinatura copiado para a area de transferencia!"
```

---

## Task 10: Add Copy Link button to MyCalendarsPage

**Files:**
- Modify: `frontend/src/components/MyCalendarsPage.vue`

- [ ] **Step 1: Add import for getApiUrl**

In the `<script setup>` block, add to the existing `api` import line:

```typescript
import api, { getApiUrl } from '@/config/api'
```

- [ ] **Step 2: Add copySubscriptionLink handler**

In the `<script setup>` block, add this function after `exportCalendar`:

```typescript
const copySubscriptionLink = async (token: string) => {
  const url = getApiUrl(`/calendars/subscribe/${token}`)
  await navigator.clipboard.writeText(url)
  // Temporarily show success state - reuse existing toast pattern
  const prev = error.value
  error.value = null
  // Use the toast service if imported, otherwise set a temporary success message
  // For now, alert is replaced by a non-blocking approach using the existing error ref
  // (toast is not imported here - use the pattern already present in other components)
  // Simple approach: just use navigator.clipboard which throws on failure
}
```

Wait — looking at the existing page, it doesn't import `toastService`. The pattern here uses `error.value` for errors only. Let me use `toastService` which is available in the codebase.

Replace the step above with:

```typescript
import { toastService } from '@/services/toastService'

const copySubscriptionLink = async (token: string) => {
  const url = getApiUrl(`/calendars/subscribe/${token}`)
  try {
    await navigator.clipboard.writeText(url)
    toastService.success(t('calendars.linkCopied'))
  } catch {
    error.value = t('errors.generic')
  }
}
```

Add `import { toastService } from '@/services/toastService'` to the imports at the top of `<script setup>`.

- [ ] **Step 3: Add the button to the card-actions section**

In the `<template>`, inside `<div class="card-actions justify-end mt-4">` (after the export button, before the edit button), add:

```html
<button class="btn btn-sm btn-info" @click.stop="copySubscriptionLink(calendar.subscription_token)">
  {{ $t('calendars.copyLink') }}
</button>
```

Full card-actions div after change:

```html
<div class="card-actions justify-end mt-4">
  <button class="btn btn-sm btn-success" @click.stop="exportCalendar(calendar.id)">
    {{ $t('calendars.export') }}
  </button>
  <button class="btn btn-sm btn-info" @click.stop="copySubscriptionLink(calendar.subscription_token)">
    {{ $t('calendars.copyLink') }}
  </button>
  <button class="btn btn-sm btn-primary" @click.stop="editCalendar(calendar.id)">
    {{ $t('calendars.edit') }}
  </button>
  <button class="btn btn-sm btn-error" @click.stop="confirmDelete(calendar.id)">
    {{ $t('calendars.delete') }}
  </button>
</div>
```

- [ ] **Step 4: Run frontend tests**

```bash
cd frontend && npm run test:unit 2>&1 | tail -20
```

Expected: all tests pass (or only pre-existing failures).

- [ ] **Step 5: Commit**

```bash
git add \
  migrations/20260408000000_add_subscription_token.sql \
  server/Cargo.toml \
  server/Cargo.lock \
  server/src/entity/calendar.rs \
  server/src/mappers/calendar.rs \
  server/src/controllers/calendar.rs \
  server/src/server.rs \
  frontend/src/types/calendar.ts \
  frontend/src/locales/en.json \
  frontend/src/locales/pt.json \
  frontend/src/components/MyCalendarsPage.vue
git commit -m "feat: add calendar subscription links via capability tokens"
```

---

## Verification

1. **Apply migration:** Run the SQL file against your dev DB. Verify existing calendars got tokens.
2. **Build backend:** `AWS_LC_SYS_PREBUILT_NASM=1 cargo build` in `server/` — no errors.
3. **Start server:** `cargo run` in `server/`.
4. **Create or load a calendar** via the frontend, navigate to My Calendars.
5. **Click "Copy Subscription Link"** — toast appears, URL in clipboard looks like `http://localhost:8080/calendars/subscribe/AbCdEf...43chars`.
6. **Paste the URL in a browser** — should return `text/calendar` iCal content (not a file download).
7. **Test in Google Calendar:** Settings > Other calendars > From URL > paste the link. Calendar should populate.
8. **Test wrong token:** `GET /calendars/subscribe/invalidtoken` should return 404.
9. **Run frontend unit tests:** `npm run test:unit` in `frontend/`.
