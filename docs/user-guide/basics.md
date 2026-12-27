# DropKit basics / 使用入门

## Workbench / 工作台

Drag files or folders from Explorer onto the window, click **Browse / 选择文件**, or press **Ctrl+V** to import files from the clipboard (an image bitmap is saved as a new PNG after confirmation). Dropped folders are listed in a confirmation dialog: enable **recursive scan** only if you want subfolders. Supported inputs show their real name, MIME type, dimensions/duration/pages and size; image rows get a small thumbnail while the larger preview lives in the editor.

把文件或文件夹从资源管理器拖进窗口，点击“选择文件”，或按 Ctrl+V 从剪贴板导入文件（位图会另存为新 PNG，需要确认）。拖入文件夹后会弹出确认框，勾选“递归”才会扫描子目录。支持的文件会显示真实文件名、类型、尺寸/时长/页数和大小；图片行会显示缩略图，更大的预览在编辑器中。

The **Suggested actions** list only contains tools compatible with every selected file; the tool pages show everything relevant to their category. Empty history shows an honest empty state — DropKit never seeds demo tasks.

“推荐操作”只列出与全部所选文件兼容的工具；工具页会列出该类别下全部可用工具。没有历史记录时显示真实的空状态，不会生成演示任务。

## Running a tool / 执行一个工具

1. Pick a tool. The editor lists the inputs, options (normal + **Advanced / 专业模式**), and the output panel.
2. Image tools have **Preview output / 预览输出** (first input, run through the real engine into a temp folder). Video, audio, PDF and file tools do not preview results.
3. Choose the destination (default: a `DropKit` folder beside each source), the conflict policy (number / skip / ask on conflict / overwrite after confirmation), an optional name suffix and a priority.
4. **Add to queue** submits and returns; **Start processing** submits and waits on the queue page. Each invalid state disables the button and names the reason (missing engine, incompatible file, empty selection, locked PDF).

1. 选择工具后，编辑页显示输入列表、参数（含“专业模式”）和输出面板。
2. 图片工具提供“预览输出”（仅第一个输入，用真实引擎在临时目录跑一遍）；视频、音频、PDF 和文件工具不预览结果。
3. 选择输出目录（默认源文件旁的 `DropKit` 文件夹）、冲突策略（追加序号 / 跳过 / 冲突时询问 / 确认后覆盖）、可选文件名后缀与优先级。
4. “加入队列”提交后返回；“开始处理”提交并跳到队列页。输入无效时按钮禁用并说明原因（未配置引擎、文件不兼容、未选文件、加密 PDF 等）。

## Outputs and safety / 输出与安全

- Originals are never modified implicitly. Results are staged in a private per-task directory beside the output, validated, then moved with a no-replace rename. With **Overwrite** a batch may replace its own older outputs, but never a selected source or a sibling task's output in the same batch.
- Batch rename previews old → new names in Rust before running. In-place rename asks for confirmation, writes a journal next to the files, uses a two-pass no-replace move for cyclic names and rolls back on failure. Recovery after a power loss is manual.
- Duplicate detection compares size, head/tail blocks, full BLAKE3 and finally bytes; it never deletes. Checksums: SHA-256, SHA-512, BLAKE3 and MD5 (legacy compatibility only).
- Disk-full, read-only, changed-during-processing, missing-file and occupied-file cases surface as an error code with details; temp files of the task are cleaned up.

- 原始文件不会被隐式修改。结果先写入输出目录旁的私有任务暂存目录，校验后再用不覆盖的改名发布。选择“覆盖”时，同一批次只能覆盖本批次更早的输出，不会覆盖任何所选源文件或同批次其它任务的输出。
- 批量重命名在运行前由 Rust 计算“旧名 → 新名”预览。原地重命名需要确认，会在文件旁写入恢复映射，循环命名使用两轮不覆盖移动并在失败时回滚；断电后的恢复需要手动完成。
- 重复文件按大小、首尾块、完整 BLAKE3 和逐字节比对确认，从不自动删除。校验算法为 SHA-256、SHA-512、BLAKE3 和仅用于兼容的 MD5。
- 磁盘已满、只读、处理期间被修改、文件缺失或被占用等情况都会显示带错误码的说明，并清理本次任务的临时文件。

## Video and audio engines / 视频与音频引擎

Settings → **Media engine** → **Choose FFmpeg** asks you to pick `ffmpeg.exe`; `ffprobe.exe` must sit in the same folder. DropKit records the SHA-256 of both, re-checks them next launch, and builds its format/encoder lists from what that FFmpeg actually reports. No binary is bundled or downloaded; the task is queued only when the engine is available and the chosen codec exists in the list.

设置 → 媒体引擎 → “选择 FFmpeg” 会让你选择 `ffmpeg.exe`，`ffprobe.exe` 必须位于同一目录。DropKit 会记录两者的 SHA-256，下次启动时重新校验，并根据该 FFmpeg 实际报告的能力生成格式与编码器列表。程序不捆绑也不下载任何二进制文件；只有在引擎可用且所选编码器在列表中时才允许提交任务。

## Queue, history and settings / 队列、历史与设置

The queue shows real per-stage progress (`probe`, `decode`, `encode`, `verify`, `publish`…), indeterminate bars where a stage cannot measure progress, elapsed time, and batch cancel. Retry creates a new task and keeps the old failure; re-encode jobs have no resume. **History** searches tool, batch and file names/paths (Windows path separators may be typed single or double), filters by status and tool, and paginates by 100.

队列显示真实的分阶段进度（probe、decode、encode、verify、publish 等），无法测量的阶段显示不确定进度条，并给出已用时间和整批取消。重试会生成新任务并保留旧的失败记录；重编码任务不支持断点续传。“处理历史”可按工具、批次、文件名/路径搜索（Windows 路径的单反斜杠或双反斜杠都能匹配），按状态和工具筛选，每页 100 条。

Settings → General: language, theme, interface scale, **start page**, **start maximized**, compact mode, queue-finished notifications. Output: destination, conflict policy, default quality. Performance: 1–8 concurrent tasks. Privacy: clear history (keeps files), **clear caches** (thumbnail + WebView cache), export redacted diagnostics.

设置 → 通用：语言、主题、界面缩放、启动页面、启动时最大化、紧凑布局、队列结束通知。输出：输出目录、冲突策略、默认质量。性能：1–8 并发。隐私：清空历史（不删文件）、清理缓存（缩略图 + WebView 缓存）、导出脱敏诊断。

## Keyboard / 键盘

Tab moves focus with a visible outline; Enter activates the focused control; Escape closes dialogs; the arrow buttons in editors reorder inputs; Ctrl+V on the workbench pastes clipboard files (not while typing in a field). Icon-only buttons carry accessible names and tooltips.

Tab 移动焦点并显示焦点轮廓；Enter 触发控件；Esc 关闭弹窗；编辑页的上下按钮调整输入顺序；在工作台按 Ctrl+V 粘贴剪贴板文件（输入框聚焦时不触发）。纯图标按钮都有可访问名称与提示。

## Where data lives / 数据位置

- Settings, history, presets, favorites and workflows: `dropkit.sqlite` in the app data folder (`%LOCALAPPDATA%\local.dropkit.workbench\` on Windows).
- Thumbnails: `thumbnails\` next to that database (bounded, safe to delete via Clear caches).
- Task staging: a hidden `.dropkit-<task-id>` folder inside the output directory, removed on completion or at next startup if a crash left it behind.
- No logs are written and nothing is uploaded.

- 设置、历史、预设、收藏与工作流保存在应用数据目录的 `dropkit.sqlite`（Windows：`%LOCALAPPDATA%\local.dropkit.workbench\`）。
- 缩略图在同目录的 `thumbnails\`（有上限，可通过“清理缓存”删除）。
- 任务暂存位于输出目录内的隐藏 `.dropkit-<任务ID>` 文件夹，完成后删除；崩溃遗留的会在下次启动时校验并清理。
- 不写日志文件，不上传任何数据。

## Troubleshooting / 常见问题

| Message / 提示 | Meaning and next step / 含义与处理 |
| --- | --- |
| EngineNotFound | No FFmpeg connected, or both executables are not in one folder. Choose the folder in Settings. / 未配置 FFmpeg，或两个程序不在同一目录。请在设置中选择。 |
| PermissionDenied | The destination or input is not writable/openable. Pick another folder or close the program holding the file. / 输出目录或输入不可写/不可读，换目录或关闭占用程序。 |
| OutputConflict | The name exists under the "Ask" policy, or an overwrite target is protected. Pick a policy in task details. / 名字冲突或目标受保护，在任务详情中选择策略。 |
| DiskFull | Free space on the destination volume and retry; the original is untouched. / 清理目标磁盘空间后重试，原始文件未变。 |
| CorruptedFile / UnsupportedFormat | The file failed signature/structure validation or is an unsupported/animated variant. / 文件签名/结构校验失败，或属于不支持的/动图类型。 |
| Incompatible | The file type does not fit the tool or the workflow step order. / 文件类型与工具或工作流步骤不匹配。 |
| Changed | The input changed while queued or during processing. Re-add it and run again. / 排队或处理期间文件发生变化，重新添加后再试。 |
| Cancelled | Cancelled by you or a stop-batch rule; no output was published from that task. / 被手动或整批失败策略取消，该任务未发布输出。 |

Still stuck? Settings → Privacy → **Export redacted diagnostics** writes a JSON with versions, stages, error codes and durations only — attach it to a bug report (no file names or paths are included).

仍未解决？在 设置 → 隐私 → 导出脱敏诊断 生成只含版本、阶段、错误码与耗时的 JSON，附到问题报告中（不含文件名与路径）。
