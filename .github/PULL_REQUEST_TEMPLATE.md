## What and why

<!-- What does this change, and why? Link the issue (Fixes #…) and the requirements it touches (e.g. STR-016). -->

## Checklist

- [ ] Target is `develop` (squash); only `release/*` and `hotfix/*` go to `main`
- [ ] Tests added or updated; `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` pass
- [ ] Web editor / extension tests pass (`npm test` in `editors/web` and `editors/vscode`), if touched
- [ ] Requirements (`doc/VDDReq`) and manual (`doc/VDDMan`) updated, README regenerated, `vdd check doc` clean – or not needed
- [ ] Line added to `## Unveröffentlicht` in `CHANGELOG.md`
- [ ] No telemetry, no runtime downloads; external programs only via `vdd_core::proc` / `proc.ts`
- [ ] Renames done with `git mv`; no copied `name.txt` UUIDs
- [ ] `THIRD_PARTY_LICENSES.txt` regenerated after dependency changes

By submitting this pull request I agree that my contribution is licensed under GPL-3.0-or-later.
