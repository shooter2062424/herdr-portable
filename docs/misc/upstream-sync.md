# 與上游同步

`app/`、`core/` 以 `git subtree --squash` 匯入。目前的來源：

| 目錄 | 來源 | commit | 版本 |
| --- | --- | --- | --- |
| `app/` | shooter2062424/herdr-app `master` | `045bfce` | 0.1.12 |
| `core/` | shooter2062424/herdr-core `master` | `cd6ba77` | 0.1.17 |

更新：

```sh
git subtree pull --prefix=app https://github.com/shooter2062424/herdr-app master --squash
git subtree pull --prefix=core https://github.com/shooter2062424/herdr-core master --squash
```

注意：

- 兩者使用不同 commit 的 Ghostty，因此各有自己的 submodule。submodule 登記在根目錄的 `.gitmodules`；`app/.gitmodules`、`core/.gitmodules` 沒有作用。
- `app/.github`、`core/.github` 是上游的檔案，在這裡不會執行。
- 程式本身仍回報上游版本號。`v1.0.0` 是這個 repo 的發佈版本。
