# Done

細節文件放在 [misc/](misc/)。

| item name | category | note |
| --- | --- | --- |
| 合併 herdr-app 與 herdr-core | repo | 以 git subtree 匯入 `app/`、`core/`。見 [upstream-sync.md](misc/upstream-sync.md) |
| app 自動啟動 core | feature | app 優先使用同資料夾的 herdr-core，沒在執行就啟動。見 [portable.md](misc/portable.md#app-如何找到-core) |
| 重開機後恢復 Claude Code session | feature | 見 [agent-resume.md](misc/agent-resume.md) |
| Portable zip 打包 | release | `scripts/package`，四個平台 |
| 成品端對端測試 | test | `scripts/smoke.py`，CI 對每個平台的 zip 執行 |
| 測試、打包、發佈流程 | ci | `.github/workflows/ci.yml`，`v*` tag 自動發佈 |
| docs 結構 | docs | `todo.md`、`done.md`、`misc/` |
