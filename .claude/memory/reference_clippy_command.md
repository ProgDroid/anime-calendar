---
name: Project clippy command (use this, not the generic one)
description: Clippy policy lives in [workspace.lints.clippy]; gate is `cargo clippy --workspace --all-targets -- -D warnings` (CI denies since 2026-12-02); toolchain pinned in rust-toolchain.toml.
type: reference
originSessionId: 75332392-b9dc-4e06-b274-05f71e4842d6
---
The lint policy (pedantic + nursery + a curated allow-list) lives in `[workspace.lints.clippy]` in the root `Cargo.toml` since 2026-12-02; each member opts in with `[lints] workspace = true`. The command is therefore bare, and the gate is zero warnings:

```bash
AWS_LC_SYS_PREBUILT_NASM=1 cargo clippy --workspace --all-targets -- -D warnings   # the CI gate
cargo clippy --fix --allow-dirty --workspace --all-targets                          # auto-fix
```

**CI denies warnings since 2026-12-02.** Before that, the step titled "Clippy (deny warnings)" passed only `-W`/`-A` flags and was green with 47 warnings on main; they were all cleared in the same change.

**The toolchain is pinned (`rust-toolchain.toml`, 1.100.1), and that pin is what keeps `-D warnings` stable.** CI previously ran `stable`: going from 1.99 to 1.100 alone added `map_unwrap_or` → `map_or_default` and a cargo "unused workspace dependency" warning, and clippy's own 1.99 suggestion `assert_eq!(v.as_slice(), [])` failed to type-check (E0282) until written `[] as [i32; 0]`. Bump the pin deliberately, in `rust-toolchain.toml`, `ci.yml` (both jobs) and the `Dockerfile` builder together, then clear what the new clippy reports.

**`cargo clippy --fix` skips `MaybeIncorrect` suggestions** (`explicit_auto_deref` on `&mut *tx` in tests, for one); they need hand edits.

**When dispatching implementer subagents:** the acceptance bar is the `-D warnings` command above, exit 0.

## Recurring gotchas this command surfaces in test code

These are the lints I keep tripping over in mapper / service tests; pre-empting them in new test code saves a clippy round-trip:

- **`cast_possible_wrap` on `len as i64`** — `Vec::len()` returns `usize`, casting to `i64` is flagged. In tests, write `i64::try_from(len).unwrap()`. (Or, if comparing to a `count: i64` from `SELECT COUNT(*)`, cast that down: `assert_eq!(usize::try_from(count).unwrap(), len)`.)
- **`cast_sign_loss` / `cast_possible_truncation`** when binding `usize` page params — the `CalendarMapper::get_calendars_by_user_paginated_with` block uses an explicit `#[allow(...)]` for these. Mirror that approach (fn-level allow with the three lints) rather than trying to cast clean.
