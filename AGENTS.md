# herdr-portable

Read [docs/misc/development.md](docs/misc/development.md) first: where code goes, how to write mods, how to test and release.

Rules that are easy to miss:

- `core/` is unmodified upstream. Do not change it.
- Community mods in `app/defaults/mods/` are pinned copies. Change `scripts/community-mods.json` and run `scripts/vendor-mods`; never edit them in place.
- Commit subjects are `[type] msg`, type one of feat, fix, docs, refactor, build, chore, release. No co-author or tool attribution.
- Every release ships Windows, macOS and Linux together.
- Keep `docs/todo.md` and `docs/done.md` current. Both are tables: item name, category, note.
