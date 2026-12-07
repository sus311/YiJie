<div align="center">

<img src="docs/images/icon.png" width="132" alt="译界" />

# 译界

**一扇门，连着两种语言。**

离线运行的 Windows 划词翻译与词汇本。支持英译中和中译英，目前只做中英文这两种语言。不联网、不注册、不需要任何 API。

[English](README.md) · 简体中文 · [展示页](https://sus311.github.io/yijie/)

</div>

<p align="center">
  <img src="docs/images/hero.png" width="860" alt="译界主窗口" />
</p>

## 名字的由来

**译**是转换，把一种说法交给另一种说法。**界**是边界，也是世界。

两种语言各自是一个世界，翻译不是把其中一个拆掉重建，而是在边界上开一扇门，让人可以走过去，再走回来。图标取的就是这个意象。一道拱门从中间分开，左半边是靛蓝色，刻着为这个项目单独生成的符文，代表需要被读懂的陌生文字。右半边是银色，笔画像羽毛笔一气呵成，代表读懂之后写下的话。两半之间有一道细细的光缝，门后有雾一样的柔光。

## 优势

- **轻、快、顺手。** 工作时选中文字按一下快捷键，结果就出现在鼠标旁边，不用切窗口。译过的词一键收进词库，空下来按顺序或随机顺手学。常驻托盘，平时几乎不占资源。
- **完全离线。** 词典、例句、OCR 和翻译模型都在本机。运行时不访问网络，不需要账号、密钥或额度。
- **平时几乎不占资源。** 常驻时进程约 12 MB。翻译句子时才加载模型，约 70 MB，空闲 20 秒后自动卸载。
- **查词是即时的。** 单词直接查本地词典，不需要加载模型。词典收录 5.8 万词条，每个词最多给 3 个释义，不会堆出一长串。
- **句子翻译够快。** 模型预热后，一般句子在 40 到 430 毫秒之间完成。
- **音标可读。** 采用剑桥、牛津词典常见的英式国际音标写法，例如 /ˈlaɪtweɪt/、/ˈmiːdiəm/。
- **词库就是一个文件。** 词汇保存在一个 JSON 文件里，原子写入，自动轮换保留 10 份备份。读取 5000 个单词只要 38 毫秒。换电脑时把文件带走即可。
- **可以整个放进一个文件夹。** 在程序旁边建一个 `data` 文件夹，配置、词库和缓存就都放在里面，不写系统目录。
- **操作顺手。** 全局快捷键、可置顶的多个浮窗、可缩到只剩一个单词的学习小窗，主窗口大小可按百分比调整。

## 功能

| 功能 | 说明 |
| --- | --- |
| 划词翻译 | 在任意程序里选中文字，按 `Ctrl + Alt + D`，在鼠标旁弹出结果。 |
| 截图翻译 | 按 `Ctrl + Alt + E` 框选屏幕区域，本地 OCR 识别后翻译。 |
| 中英互译 | 英译中、中译英，自动判断方向。 |
| 单词释义 | 音标、最多 3 个释义、例句，一键复制，一键收藏。 |
| 词库 | 一行一词，每页 25 个，点击查看详情，支持搜索与删除。 |
| 学习 | 逐个浏览已收藏的单词，可选按顺序或随机，也可缩成只显示单词的小窗放在屏幕边上。 |
| 窗口置顶（Always on Top） | 结果浮窗可钉住（Pin），钉住后始终显示在其他窗口之上，点击别处不会关闭。支持多窗口并行置顶，上限 1 到 10 个，默认 5 个，超出时自动关闭最早的一个。每个钉住的窗口可单独最小化到任务栏。 |
| 托盘常驻 | 关闭窗口后仍在托盘里待命，右键可以打开主窗口或退出。 |
| 快捷键录入 | 在设置里直接按下组合键即可录入，无需手动输入。 |
| 窗口缩放 | 以默认大小为基准，设置百分比，下限 85%，上限为屏幕可容纳的大小。可恢复默认设置，不影响词库。 |

<p align="center">
  <img src="docs/images/popup.png" width="32%" alt="划词浮窗" />
  <img src="docs/images/vocabulary.png" width="32%" alt="词库" />
  <img src="docs/images/learn.png" width="32%" alt="学习" />
</p>

## 安装与使用

### 直接使用安装包

到 [Releases](../../releases) 页面下载最新的 `YiJie_x.y.z_x64-setup.exe`，双击安装即可。安装包为当前用户安装，不需要管理员权限，约 166 MB。系统需要 Windows 10 或更新版本，并带有 WebView2（Windows 11 自带）。

### 默认快捷键

| 操作 | 快捷键 |
| --- | --- |
| 划词翻译 | `Ctrl + Alt + D` |
| 截图翻译 | `Ctrl + Alt + E` |
| 打开主窗口 | `Ctrl + Alt + F` |

三个快捷键都可以在设置中改成别的组合，直接按下想要的键即可录入。

### 数据保存在哪里

默认保存在当前用户的应用数据目录中，包含 `config.json` 和 `vocabulary.json`。想让数据跟着程序走，就在 `light-translate.exe` 旁边新建一个名为 `data` 的文件夹，程序会改用这个文件夹。换设备时复制词库文件即可。

## 组成

```mermaid
flowchart LR
  A[选中文字 / 截图] --> B[Rust 后端]
  B --> C{单词还是句子}
  C -- 单词 --> D[本地词典 + 音标 + 例句]
  C -- 句子 --> E[翻译进程]
  B --> F[Tesseract OCR]
  F --> C
  E --> G[CTranslate2 + OPUS-MT]
  D --> H[Vue 界面 / 浮窗]
  G --> H
  H --> I[词库 JSON]
```

| 部分 | 采用的技术 |
| --- | --- |
| 应用框架 | Tauri 2、Rust |
| 界面 | Vue 3、TypeScript、Naive UI |
| 取词 | Windows UI Automation，必要时模拟复制并恢复剪贴板 |
| 截图 | xcap |
| OCR | tesseract.js，使用 eng 与 chi_sim 语言包 |
| 翻译模型 | Argos Translate 的 OPUS-MT 英中与中英模型，int8 量化 |
| 推理引擎 | CTranslate2、SentencePiece，由内嵌的 Python 运行时启动为子进程 |
| 词典 | ECDICT |
| 音标 | ECDICT 与 ipa-dict，统一为英式国际音标 |
| 例句 | Tatoeba |

翻译模型运行在独立的子进程里，只在需要时启动，空闲后退出，所以主程序常驻时很小。

## 从源码构建

需要 Windows、Rust（MSVC 工具链）、Node.js 20 以上、Python 3.9 以上。

```powershell
git clone https://github.com/sus311/yijie.git
cd yijie

# 下载翻译模型和 Python 运行时，放进 src-tauri/data
python scripts/fetch_assets.py

npm ci
npx tauri build
```

安装包生成在 `src-tauri/target/release/bundle/nsis/`。开发时用 `npx tauri dev`。

测试：

```powershell
npm run typecheck
cd src-tauri
cargo test
cargo run --release --example offline_smoke
```

## 让 AI 助手帮你装

把下面这段话发给任何能执行命令的 AI 助手（Codex、Claude Code、Cursor 等），它会读取仓库里的 `AGENTS.md` 并完成下载、构建和安装。

```text
请在 Windows 上帮我部署开源项目「译界」。
1. git clone https://github.com/sus311/yijie.git，进入目录。
2. 阅读 AGENTS.md，按里面的步骤操作。
3. 如果只想使用，不需要构建，请到仓库 Releases 页面下载最新的 setup.exe 并静默安装。
4. 完成后告诉我安装位置，以及怎么用 Ctrl+Alt+D 划词翻译。
```

## 常见问题

**需要联网吗？** 安装之后不需要。从源码构建时，`fetch_assets.py` 会联网下载一次模型和运行时。

**支持别的语言吗？** 目前只做中英互译，这样模型最小、速度最快。

**为什么安装包这么大？** 里面包含两个翻译模型、Python 运行时和词典。安装后约 271 MB，这是离线能力的代价，运行时占用仍然很小。

**翻译不准怎么办？** 句子翻译用的是体积小的 OPUS-MT 模型，长句和专业文本会有偏差。单词有词典兜底，结果更稳定。

## 许可

代码以 [MIT](LICENSE) 许可发布。词典、例句和模型各有自己的许可，见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
