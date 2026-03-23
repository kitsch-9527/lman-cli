# lman-cli

一个基于终端的 Linux 命令文档模糊检索工具（TUI）。

- 数据源：`node_modules/linux-command`
  - `dist/data.json` 提供命令 `n` / `d` / `p`
  - `command/*.md` 提供对应文档内容
- 渲染：使用 [`md-tui`](https://github.com/henriklovhaug/md-tui) 在终端中解析并渲染 Markdown
- 运行时：文档与索引已通过 `include_str!` / `include_dir!` **编译期内嵌**，无需在运行时依赖 `node_modules`

## 功能

1. 按关键词快速模糊查找命令（匹配 `n` 与 `d`）
2. 列表 + 预览双栏（Vim 风格键位）
3. `/` 进入搜索模式，高亮匹配片段（在列表/预览/文档中生效）
4. `n` / `N` 在匹配结果之间跳转
5. `Enter` 打开全屏文档，支持在文档内继续滚动与跳转

## 运行

开发运行：

```bash
cargo run
```

如果你已经构建过发布版可直接运行 `target/.../release/lman-cli`

## 键位（Vim 风格）

### 列表/预览（Normal 模式）

- `h` / `l`：切换焦点（左列表 / 右预览）
- `j` / `k`：在当前焦点面板内上下滚动/移动
- `gg`：在列表焦点时跳到首项；在预览焦点时跳到预览顶部
- `G`：在列表焦点时跳到末项；在预览焦点时跳到预览底部
- `/`：进入搜索模式
- `Enter`：打开当前选中的命令文档（进入 Doc 模式）
- `q`：退出程序

### 搜索模式（Search 模式）

- `Esc`：退出搜索，回到 Normal
- `Enter`：确认搜索，回到 Normal（列表会按新关键词刷新）
- `Backspace`：删除一个字符
- 其他字符：追加到搜索关键词（实时刷新匹配）

### 全屏文档（Doc 模式）

- `j` / `k`：文档滚动
- `gg` / `G`：文档顶部 / 底部
- `n` / `N`：在当前文档的匹配结果之间跳转
- `q` / `Esc`：返回列表

## 跨平台 Release 构建（fish）

提供脚本：`scripts/build.fish`

默认同时编译 Linux + Windows：

```fish
fish scripts/build.fish
```

只编译 Linux：

```fish
fish scripts/build.fish linux
```

只编译 Windows：

```fish
fish scripts/build.fish windows
```

产物将复制到 `dist/`：

- `dist/lman-cli-x86_64-unknown-linux-gnu`
- `dist/lman-cli-x86_64-pc-windows-gnu.exe`

## Bun 说明

本项目使用 Bun 管理 `linux-command` 的 JS 依赖（仅用于提供命令索引和 Markdown 文档源）。

安装依赖：

```bash
bun install
```

更新 `linux-command` 后，重新编译 Rust 可执行文件以刷新内嵌资源：

```bash
bun add linux-command@latest
cargo build --release
```

说明：

- `node_modules/linux-command/dist/data.json` 与 `node_modules/linux-command/command/*.md`
  会在编译期被内嵌进二进制
- 运行时不依赖 Bun 或 Node.js，仅在更新/同步数据源时需要 Bun

## 构建依赖

- Rust：建议使用稳定版
- TUI：`ratatui` + `crossterm`
- Markdown 渲染：`md-tui`
