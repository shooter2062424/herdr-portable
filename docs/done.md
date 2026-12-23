# Done

細節文件放在 [misc/](misc/)。

| item name | category | note |
| --- | --- | --- |
| 合併 herdr-app 與 herdr-core | repo | 以 git subtree 匯入 `app/`、`core/`。見 [upstream-sync.md](misc/upstream-sync.md) |
| 升級到上游 app 0.1.21、core 0.1.23 | repo | 社群 mod 需要；core 恢復為未修改的上游 |
| app 自動啟動 core | feature | app 優先使用同資料夾的 herdr-core，沒在執行就啟動。見 [portable.md](misc/portable.md#app-如何找到-core) |
| 重開機後恢復 Claude Code session | feature | 透過 core 的 OSC 7577。見 [agent-resume.md](misc/agent-resume.md) |
| Agent 編排與視覺化 | feature | 「Orchestrate agents」與 Agent Flow。見 [studio.md](misc/studio.md) |
| Mod 搜尋、審閱、安裝、分享 | feature | 左下角「Mods from GitHub」。見 [studio.md](misc/studio.md) |
| 網頁互動 | feature | Web tab，人與 agent 共用 Chromium |
| 檔案編輯器與語法高亮 | feature | herdr-powertools |
| 進階 Git 整合 | feature | Git 圖、diff、commit、PR 與 CI 狀態、Issues |
| Integrations 頁：安裝、重新安裝、狀態、開關 | feature | Settings → Integrations，14 種 agent。見 [studio.md](misc/studio.md#integrations) |
| Codex、Copilot、Gemini、Pi 等 agent 的 resume | feature | 見 [agent-resume.md](misc/agent-resume.md#各-agent-的支援) |
| 視窗內更新器與進度條 | feature | 左下角按鈕，追蹤本 repo 的 GitHub release。見 [studio.md](misc/studio.md#更新) |
| Agent 與 mod 開發指南 | docs | [development.md](misc/development.md) |
| Portable 打包 | release | `scripts/package`：Windows x64、macOS arm64、Linux x64／arm64，一起發佈 |
| 成品端對端測試 | test | `scripts/smoke.py`，CI 對每個平台的成品執行 |
| 測試、打包、發佈流程 | ci | `.github/workflows/ci.yml`，`v*` tag 自動發佈 |
| docs 結構 | docs | `todo.md`、`done.md`、`misc/` |
