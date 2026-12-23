# herdr-portable

把 [herdr-app](app/)（桌面視窗）與 [herdr-core](core/)（執行終端的背景程式）放在同一個 repo，並打包成免安裝的 zip。

- 解壓縮後開啟 herdr-app 即可。herdr-core 沒在執行時，app 會自動啟動旁邊那一份。
- 重開機後，原本開著的 Claude Code session 會在原本的窗格自動 `claude --resume`。
- 內建編輯器、Git、瀏覽器分頁、agent 編排與視覺化、mod 管理，見 [docs/misc/studio.md](docs/misc/studio.md)。
- 左下角按鈕追蹤本 repo 的新版本，一鍵更新。

下載：[Releases](https://github.com/shooter2062424/herdr-portable/releases)。使用方式見 [docs/misc/portable.md](docs/misc/portable.md)。

## 目錄

| 路徑 | 內容 |
| --- | --- |
| `app/` | herdr-app 原始碼（git subtree） |
| `core/` | herdr-core 原始碼（git subtree） |
| `scripts/package` | 建置兩者並打包成 `dist/herdr-portable-<版本>-<平台>.zip` |
| `scripts/smoke.py` | 對解壓縮後的成品做端對端測試 |
| `scripts/vendor-mods` | 複製 `community-mods.json` 固定版本的社群 mod |
| `docs/` | [todo](docs/todo.md)、[done](docs/done.md) 與細節文件 `misc/` |

## 自行建置

開發 mod 或讓 agent 修改本 repo 前，先讀 [docs/misc/development.md](docs/misc/development.md)。

需要 Rust 1.95.0、Zig 0.16.0。Linux 另需 `musl` target 與 [.github/actions/setup/action.yml](.github/actions/setup/action.yml) 列出的套件。

```sh
git submodule update --init --depth 1
scripts/package dev
```

推送 `v*` tag 會在 CI 全部通過後建立 GitHub release。

## 授權

本 repo 新增的內容採 [MIT](LICENSE)。`app/` 與 `core/`（包含其中的修改）維持各自的 Apache-2.0 授權。內建社群 mod 的授權在 [licenses/community/](licenses/community/)。
