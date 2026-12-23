# 與上游同步

`app/`、`core/` 以 `git subtree --squash` 匯入。目前的來源：

| 目錄 | 來源 | tag | 版本 |
| --- | --- | --- | --- |
| `app/` | herdrdev/herdr-app | `v0.1.21` | 0.1.21 |
| `core/` | herdrdev/herdr-core | `v0.1.23` | 0.1.23 |

更新（把 tag 換成新版）：

```sh
git subtree pull --prefix=app https://github.com/herdrdev/herdr-app v0.1.21 --squash -m "[build] update app to upstream 0.1.21"
git subtree pull --prefix=core https://github.com/herdrdev/herdr-core v0.1.23 --squash -m "[build] update core to upstream 0.1.23"
```

注意：

- 只同步正式版 tag。`core/` 必須與上游完全相同。
- `app/` 的修改集中在 `src/portable*`、`src/agent_resume.rs`、`src/core_bin.rs`、`defaults/mods/studio`，其餘檔案只有少量接線。
- 同步後更新 `scripts/community-mods.json`：社群 mod 會跟著 Herdr 版本變動。
- 兩者使用不同 commit 的 Ghostty，因此各有自己的 submodule。submodule 登記在根目錄的 `.gitmodules`；`app/.gitmodules`、`core/.gitmodules` 沒有作用。
- `app/.github`、`core/.github` 是上游的檔案，在這裡不會執行。
- 程式本身仍回報上游版本號。`v1.0.0` 是這個 repo 的發佈版本。
