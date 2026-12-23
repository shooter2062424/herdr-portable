# Agent 與 mod 開發指南

給未來的開發者與 coding agent。先讀這一頁，再依工作讀對應文件。

| 要做的事 | 讀 |
| --- | --- |
| 寫或改 mod、版面、快捷鍵 | [app/defaults/AGENTS.md](../../app/defaults/AGENTS.md)（完整指南），型別在 `app/defaults/herdr.d.ts` 與 `app/api/gpui-kit.d.ts` |
| 改 app（Rust） | [app/AGENTS.md](../../app/AGENTS.md) |
| 從命令列操作終端與 agent | `hc --skill` |
| 從命令列操作視窗 | `herdr-app --skill` |
| 與上游同步 | [upstream-sync.md](upstream-sync.md) |

## 程式放哪裡

| 路徑 | 內容 |
| --- | --- |
| `core/` | 純上游，**不要修改**。需要的行為請做在 `app/` |
| `app/src/portable.rs`、`app/src/portable/` | 本 repo 的 Rust 功能：更新、mod 安裝、Integrations（`integrations.rs`） |
| `app/src/agent_resume.rs` | 重開機後恢復 Claude Code |
| `app/defaults/mods/studio/` | 本 repo 的面板 |
| `app/defaults/layouts/studio.json` | 預設版面 |
| `app/defaults/mods/` 其餘 | 上游 mod，以及 `scripts/community-mods.json` 列出的社群 mod |

原則：能用 mod 做的就不要改 Rust。對上游檔案的修改保持最小，否則每次同步都會衝突。

## 寫一個 mod

1. 在 `~/.config/herdr-app/mods/<name>/` 建立 `main.js` 與 `mod.json`。存檔後視窗立即重新載入。

   ```js
   import { View, div } from "gpui-kit";
   import { agents, theme } from "herdr";

   export default class Waiting extends View {
     render() {
       const t = theme();
       const waiting = agents().filter((a) => a.status === "blocked");
       return div().size_full().p(12).text_color(t.foreground).child(`${waiting.length} waiting for you`);
     }
   }
   ```

   ```json
   { "place": "right", "size": 280, "title": "Waiting" }
   ```

2. 檢查能否載入：

   ```sh
   herdr-app check ~/.config/herdr-app/mods/<name>
   ```

3. 看實際畫面與錯誤：

   ```sh
   herdr-app status
   ```

   ```sh
   herdr-app shot shot.png
   ```

常見錯誤：

- `render()` 必須是同步的，而且要快。慢的工作放在 `cx.spawn(async (cx) => { ... })`，完成後呼叫 `cx.notify()`。
- 沒有 DOM、CSS、Node API 或 `setTimeout`。計時用 `cx.timer`。
- `exec()` 在 Windows 找不到 `sh`。參考 `app/defaults/mods/git-panel/sh.js`。
- 顏色取自 `theme()`，深色與淺色都要能看。
- `checking()` 為真時不要啟動程式或寫檔。

要隨 release 內建：把資料夾放進 `app/defaults/mods/`，並加入 `app/defaults/layouts/studio.json` 或 `studio/bar.js`。

## 加入或更新社群 mod

mod 是可信任的程式碼，因此固定 commit，並先讀過再收。

1. 讀該 repo 的授權與所有程式碼：執行哪些程式、連到哪裡、寫哪些檔案。
2. 在 `scripts/community-mods.json` 填入完整 commit、授權檔與路徑。
3. 執行：

   ```sh
   scripts/vendor-mods
   ```

不要直接修改複製進來的檔案；CI 會以 `scripts/vendor-mods --check` 比對。

## 讓 agent 使用 Herdr

agent 讀的說明是 `app/src/portable/SKILL.md`。改它時：

- 保持簡短。細節放在 `hc --skill` 與 `herdr-app --skill`。
- `{{HC}}`、`{{HERDR_APP}}` 會換成實際路徑。
- 每個範例指令都要先親自執行過。

## 建置與測試

需要 Rust 1.95.0、Zig 0.16.0，Linux 套件見 `.github/actions/setup/action.yml`。

```sh
cd app && cargo test --locked
```

```sh
scripts/package dev
```

```sh
python3 scripts/smoke.py dist/herdr-portable-dev-linux-x86_64 --window
```

`smoke.py` 對成品測試：開窗、自動啟動 core、恢復 session、更新、載入所有內建 mod。請用一般使用者執行；core 以 root 或系統管理員執行時不會恢復程式。

改了 mod 可用的函式時，更新 `app/defaults/herdr.d.ts`，再執行：

```sh
cd app && just api-update
```

測試時不要碰使用者正在用的 Herdr：設定自己的 `HERDR_APP_HOME`、`HC_SESSION`、`XDG_STATE_HOME`。

## Commit 與發佈

- 標題格式 `[type] msg`。`type` 只能是 `feat`、`fix`、`docs`、`refactor`、`build`、`chore`、`release`。
- 不加 `Co-Authored-By` 或其他工具署名。
- 每次發佈都同時包含 Windows、macOS、Linux。任一平台沒通過就不會發佈。

發佈步驟：

1. 更新 `docs/misc/release-notes.md`、`docs/todo.md`、`docs/done.md`。
2. 確認 CI 全部通過。
3. 建立 tag，擇一：
   - GitHub 網頁：**Releases → Draft a new release → Choose a tag**，輸入 `v1.2.3` 並選 **Create new tag**，**Target** 選要發佈的分支，按 **Publish release**。
   - 本機：

     ```sh
     git tag v1.2.3 && git push origin v1.2.3
     ```

CI 會重新測試、打包，約 30 分鐘後把檔案與說明放進該 release。任一平台沒通過就不會有檔案。使用者視窗左下角的更新按鈕會在一小時內出現。

雲端的 Claude Code session 不能推送 tag，這一步要由人來做。

macOS 工作若顯示 `cancelled`，通常是 GitHub 沒有可用機器：在該次執行按 **Re-run failed jobs**。
