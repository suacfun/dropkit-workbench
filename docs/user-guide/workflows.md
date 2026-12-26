# Linear workflows / 线性工作流

Open Workflows and select an example, or name a new plan. Add a step, select its row to edit options, and use the handle or arrow buttons to reorder. A checkbox enables or skips a step. Save, duplicate, import or export from the editor. Importing loads a draft with a fresh identity. Review it, then save or run it. A new JSON path is required for export.

打开自动化工作流，选择内置示例或新建并命名。点击步骤编辑参数，拖动手柄或使用上下箭头排序，用复选框启用或跳过步骤。导入只生成新草稿，确认后再保存或运行。导出时请选择未占用的 JSON 文件名。

| Example | Input | Result |
| --- | --- | --- |
| [Web / 网站图片](workflows/web.json) | Static image | Fit within 1600×1600, clear EXIF, convert to lossless WebP and re-encode. Repeated encoding is not guaranteed to reduce size. |
| [Share / 视频分享](workflows/share.json) | MP4 with compatible streams | First 30 seconds or less, keyframe trim, high quality MP4, balanced compression. Repeated lossy encoding can degrade quality. |
| [Sound / 提取音频](workflows/sound.json) | Video with audio | Copy audio, encode MP3, append -audio. |
| [Binder / 文档整理](workflows/binder.json) | 2–128 PDFs | Merge in list order and append -merged. |

In the output panel choose the destination and conflict policy. The initial order of grouped tools is the input list order. Otherwise each file gets a separate queue entry with the same batch ID. Continue isolates failures. Stop batch requests cancellation of remaining jobs and cannot undo already-published results.

在输出面板设置目录和冲突策略。合并操作按列表顺序运行，其余操作通常每个文件生成一项任务。选择“继续处理其他文件”可隔离失败。选择“取消本批其他文件”会请求取消剩余任务，已输出的结果会保留。

## File format

The [JSON Schema](workflows/workflow.schema.json) describes version 1. Only built-in actions are accepted. At most 24 steps, at most 256 KiB. Outputs feed the next enabled step. A grouping tool must come first. Multiple outputs end a pipeline. A final rename changes the output name only. Files, passwords, engine paths and output directories are not portable. Rust also validates ranges, input constraints and compatibility at runtime. Staging directories are cleaned on return, and identifiable interrupted stages are checked at next startup.

配置文件不能授予文件系统权限。内置工具以外的动作、未知字段、原地改名和不兼容的步骤会被拒绝。受密码保护的 PDF 需要运行时输入有权使用的密码，输出副本不加密。媒体示例需要自行配置本地 FFmpeg 与 FFprobe。
