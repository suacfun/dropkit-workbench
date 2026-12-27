# DropKit 万能文件工作台

**Drop anything. Do everything.**

DropKit 是一个免费、离线优先的 Windows 桌面文件工作台：转换和压缩图片、转码与裁剪视频、提取音频、整理 PDF 页面、批量重命名、查找重复文件、计算校验值，还能把内置工具串成线性自动化工作流。基于 Tauri 2、React 与 Rust 构建。无账号、无广告、无上传、无遥测。产品名称暂定，目前没有公开发布的签名版本。

[English](README.md)

## 当前可用功能（0.5.0-alpha.1 本地评估版）

- **图片**：静态 PNG、JPEG、WebP、BMP 的格式转换、压缩、缩放、裁剪、透明背景填充与元数据清理。JPEG 与 WebP 支持质量设置；JPEG 与有损 WebP 支持近似目标体积（有次数上限，不保证精确命中）。WebP 也可以选择无损编码。动图会被拒绝，可能造成静默数据损失的 16 位 / ICC 等场景需要明确同意。
- **视频**：支持 MP4、MOV、MKV、WebM 容器，可用编码器以本地 FFmpeg 实际报告的能力为准。提供质量预设压缩、关键帧快速裁剪或精确重编码裁剪、调色板 GIF、提取音轨。
- **音频**：MP3、WAV、FLAC、AAC、OGG 互转，裁剪、合并、调节音量、移除容器元数据。
- **PDF**：合并、拆分、提取页面、重排、旋转；加密文档在运行时输入密码且不保存；导出未加密副本或可能导致数字签名失效时会要求确认。
- **文件**：带实时预览与冲突检测的批量重命名（原地改名需确认并写入恢复映射，处理循环命名），不会自动删除的逐字节重复文件检测，按规则分类，SHA-256 / SHA-512 / BLAKE3 / 兼容用 MD5 校验。
- **工作流**：带版本的线性 JSON 格式，支持导入导出与 Schema 校验，内置四个示例，显示每个步骤的真实进度，并可设置失败处理策略。工作流不携带路径或命令。
- **队列与历史**：所有工具共用同一个调度器：优先级、并发上限、批量取消、失败重试（生成新任务）、异常退出恢复、带搜索筛选的 SQLite 历史、收藏、预设、脱敏诊断导出。
- **桌面体验**：中英文切换、浅色 / 深色 / 跟随系统、紧凑模式、界面缩放、可选的启动页面与启动时最大化、键盘导航与可访问名称、虚拟化列表、系统文件选择器、真实 OLE 拖放和剪贴板导入。
- **缓存**：图片预览使用有上限的磁盘缩略图缓存（按路径、大小和修改时间区分）；“设置 → 隐私 → 清理缓存”会清除缩略图缓存与 WebView 缓存，不影响历史记录、设置和文件。

运行中的界面截图（由调试构建实际截取，中文界面）：

![浅色主题工作台](docs/screenshots/workbench-light.png)
![深色主题工作台](docs/screenshots/workbench-dark.png)

更多截图见 [docs/screenshots](docs/screenshots)：拖入图片后的推荐操作（`workbench-files.png`）、图片转换编辑器的实时预览（`image-editor.png`）以及包含启动页面、启动时最大化和缓存选项的设置页（`settings-light.png`）。

## 系统要求

- Windows 10 22H2 或 Windows 11，x64
- Microsoft Edge WebView2 Runtime（当前 Windows 通常已自带）
- 视频与音频工具需要自行在“设置 → 媒体引擎”中选择可信的 FFmpeg 与 FFprobe；DropKit 不捆绑也不下载。两个程序必须位于同一目录，其 SHA-256 会被记录并在复用时校验。

## 快速开始

1. 启动 DropKit，默认进入“工作台”。
2. 拖入图片（或点击“浏览”），选择推荐操作，调整参数并查看预览。
3. 选择输出目录，或保留每个源文件旁的 `DropKit` 文件夹，然后开始处理。
4. 在“任务队列”查看真实进度，在“处理历史”查看结果、警告和错误。

工作台、引擎配置、安全规则、键盘操作与常见问题的中英文说明见 [docs/user-guide/basics.md](docs/user-guide/basics.md)；工作流另有[使用文档](docs/user-guide/workflows.md)。

原始文件不会被隐式修改。默认遇到重名自动追加序号；覆盖需要按批次明确确认。原地重命名需要确认，并会在文件旁写入恢复映射。

## 隐私

- 全程本地处理。应用不发起网络请求，没有账号或远程服务。
- 设置、收藏、预设、历史和工作流保存在本地 SQLite 数据库。历史会记录输入 / 输出路径，可在设置中清空。
- 诊断导出只包含工具名、状态、阶段、错误码、步骤数和耗时，不含路径或文件内容。
- 加密 PDF 的密码仅在本次运行的内存中使用，不写入历史、设置或日志。

## 已知限制

- 长时间的原生编解码（大图或 PDF 页面操作）只能在下一个检查点响应取消；FFmpeg 任务会连同子进程树一起终止。
- 不支持动图转换（不会静默丢帧）；视频转 GIF 之外的动图输出尚未实现。
- PDF 输出未加密；页面编辑不保证保留文档级表单、书签、标签和跨页链接；提取页面不能当作涂黑脱敏。
- 每个视频任务只能选择一个音轨；字幕流仅在容器兼容时复制。
- 不支持硬件编码与 HDR 色调映射；GIF 最长 90 秒。
- 仅在生成测试素材和指定的本地 FFmpeg 构建上验证过（构建参数见 [docs/development](docs/development)）。尚未在第二台 Windows 机器上验证，也未进行代码签名，SmartScreen 可能提示。

## 从源码构建

安装 Node 24 LTS（24.15+）、Rust stable MSVC、Visual Studio C++ 生成工具、Windows SDK 和 WebView2。

```powershell
npm ci
npm run tauri -- dev
```

构建独立程序与 NSIS 安装包：

```powershell
npm run tauri -- build --bundles nsis
```

输出位于 `target/release/dropkit.exe` 和 `target/release/bundle/nsis`。`scripts/build-windows.ps1` 还会在 `artifacts/` 生成未签名的便携 ZIP、校验文件、许可证与声明。

## 验证

在已连接 Windows 桌面的环境下，于仓库根目录运行：

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
npm run check
npm test
npm run build
cargo build -p dropkit --features custom-protocol
npm run e2e
```

`scripts/prepare-test-media.ps1` 与 `DROPKIT_TEST_MEDIA` 说明了需要显式启用的 FFmpeg 测试如何取得可信的测试引擎。`scripts/benchmark.ps1` 用于固定批次的性能测量；`scripts/notices.py` 根据锁文件重新生成第三方声明。结果与限制记录在 [docs/development](docs/development/quality-review.md)。

## 仓库结构

- `apps/desktop` —— React 界面与 Tauri 宿主（命令、授权、剪贴板、单实例窗口）。
- `crates/dropkit-engine` —— 调度器、存储、工具注册表、图片 / 媒体 / PDF / 文件引擎与工作流 Schema。
- `docs` —— 架构、开发记录、用户指南与许可证文本。
- `tests/e2e` —— Playwright + 真实 WebView2 桌面测试，含系统选择器与拖放辅助脚本。
- `scripts` —— 构建、声明生成、性能测试与 Windows 输入工具。

## 参与贡献

见 [CONTRIBUTING.md](CONTRIBUTING.md)。提交缺陷时请附上版本、Windows 版本、复现步骤和脱敏诊断信息。安全问题见 [SECURITY.md](SECURITY.md)。本项目遵循 [行为准则](CODE_OF_CONDUCT.md)。

## 许可证

DropKit 自有代码使用 Apache-2.0。第三方 crate、组件与构建工具沿用各自许可证，见 [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt) 和 [NOTICE](NOTICE)。FFmpeg / FFprobe 不随项目分发。名称与图标为暂定方案，正式发布前需要完成商标审查。
