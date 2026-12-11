<div align="center">

<img src="docs/images/wordmark.png" width="435" alt="译界" />

**开异界之门，听两界之音。**

翻译它，记住它。离线运行的 Windows 划词翻译与词汇本。支持英译中和中译英，目前只做中英文这两种语言。不联网、不注册、不需要任何 API。

[English](README.md) · 简体中文 · [展示页](https://sus311.github.io/YiJie/)

</div>

<p align="center">
  <img src="docs/images/hero.png" width="860" alt="译界主窗口" />
</p>

## 为什么是译界

- **轻、快、顺手。** 工作时选中文字按一下快捷键，结果就出现在鼠标旁边，不用切窗口。译过的词一键收进记忆，空下来按顺序或随机温习。常驻托盘，安安静静。
- **完全离线。** 词典、例句、OCR 和翻译模型都在本机。运行时不访问网络，不需要账号、密钥或额度。
- **资源占用可控。** 主窗口空闲约 66 MB。句子翻译交给独立的引擎进程（一个小程序，约 9.9 MB），按需启动，空闲 20 秒自动退出并释放内存。
- **查词是即时的。** 单词和短语先查本地词典，不加载模型，0 到 50 毫秒返回。词典含 5.8 万词条、2820 条不规则变形和 59906 条常见短语，每个词最多给 3 个释义，不会堆出一长串。
- **句子翻译够快。** 冷启动到第一句译文约 0.4 秒；预热后 24 句连续翻译 0.73 秒（英译中）。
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
| 记忆 · 词库 | 一行一词，每页 25 个，点击查看详情，支持搜索与删除。译过的词，慢慢存成自己的记忆。 |
| 温习 · 学习 | 逐个回顾已收藏的单词，可选按顺序或随机，也可缩成只显示单词的小窗放在屏幕边上。碎片时间里，让记忆沉淀成思考。 |
| 窗口置顶（Always on Top） | 结果浮窗可钉住（Pin），钉住后始终显示在其他窗口之上，点击别处不会关闭。支持多窗口并行置顶，上限 1 到 10 个，默认 5 个，超出时自动关闭最早的一个。每个钉住的窗口可单独最小化到任务栏。 |
| 托盘常驻 | 关闭窗口后仍在托盘里待命，右键可以打开主窗口或退出。 |
| 快捷键录入 | 在设置里直接按下组合键即可录入，无需手动输入。 |
| 窗口缩放 | 以默认大小为基准，设置百分比，下限 85%，上限为屏幕可容纳的大小。可恢复默认设置，不影响词库。 |

<p align="center">
  <img src="docs/images/shot-selection.png" width="49%" alt="划词浮窗" />
  <img src="docs/images/shot-ocr.png" width="49%" alt="截图翻译" />
</p>

<p align="center">
  <img src="docs/images/shot-pinned.png" width="49%" alt="置顶浮窗" />
  <img src="docs/images/shot-vocabulary.png" width="49%" alt="词库" />
</p>

<p align="center">
  <img src="docs/images/shot-learn.png" width="49%" alt="学习" />
  <img src="docs/images/shot-settings.png" width="49%" alt="设置" />
</p>

## 安装与使用

### 直接使用安装包

到 [Releases](../../releases) 页面下载最新的 `YiJie_x.y.z_x64-setup.exe`，双击安装即可。安装包为当前用户安装，不需要管理员权限，约 85 MB。系统需要 Windows 10 或更新版本，并带有 WebView2（Windows 11 自带）；CPU 需支持 SSSE3（2006 年后的 Intel、2011 年后的 AMD 基本都满足）。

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
  E --> G[Bergamot 引擎 + Mozilla 模型]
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
| 翻译模型 | Mozilla Firefox Translations 的英中与中英 base-memory 模型，int8 量化 |
| 推理引擎 | bergamot-translator（Marian、intgemm、SentencePiece），独立引擎进程 |
| 词典 | ECDICT |
| 音标 | ECDICT 与 ipa-dict，统一为英式国际音标 |
| 例句 | Tatoeba |

翻译引擎运行在独立的进程里，只在需要时启动，空闲后退出，所以主程序常驻时很小。

## 从源码构建

需要 Windows、Rust（MSVC 工具链）、Node.js 20 以上、Python 3（只用标准库，下载素材时用一次）。

```powershell
git clone https://github.com/sus311/YiJie.git
cd yijie

# 下载翻译模型，放进 src-tauri/data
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
1. git clone https://github.com/sus311/YiJie.git，进入目录。
2. 阅读 AGENTS.md，按里面的步骤操作。
3. 如果只想使用，不需要构建，请到仓库 Releases 页面下载最新的 setup.exe 并静默安装。
4. 完成后告诉我安装位置，以及怎么用 Ctrl+Alt+D 划词翻译。
```

## 常见问题

**需要联网吗？** 安装之后不需要。从源码构建时，`fetch_assets.py` 会联网下载一次模型。

**支持别的语言吗？** 目前只做中英互译，这样模型最小、速度最快。

**为什么安装包这么大？** 里面包含两个翻译模型（99 MB）、引擎（9.9 MB）和词典。安装包 84.7 MB，安装后约 132 MB，这是离线能力的代价，运行时占用仍然不大。

**翻译不准怎么办？** 句子翻译用 Mozilla 的轻量本地模型（flores200-plus 基准 COMET22 得分 0.86），日常句子表现正常，长句和专业文本会有偏差。单词有词典兜底，结果更稳定。

## 许可

代码以 [MIT](LICENSE) 许可发布。词典、例句和模型各有自己的许可，见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
