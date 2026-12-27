# DropKit 0.5.0-alpha.1

**Local Windows x64 evaluation build. Unsigned.** SmartScreen may display a warning. A checksum detects changes but does not identify the publisher. Verify where a build came from before opening it.

Windows 10 22H2 or Windows 11 with Microsoft Edge WebView2 Runtime is required. The NSIS installer is per user. The standalone ZIP runs after extraction and uses the same local app-data directory as the installed executable. Close other copies first. No automatic update service.

- Convert, compress, resize or crop static PNG, JPEG, WebP and BMP files. JPEG and WebP offer quality control; WebP also has a lossless option.
- Connect your own trusted FFmpeg and FFprobe in Settings for audio and video.
- Edit PDF pages, organize copies, rename a batch, find exact duplicates and calculate checksums.
- Save settings, favorites, presets, history and linear workflows locally.

Try a copy of a small image first. Select a format, preview and start processing. Look in the DropKit directory beside the input unless you chose another directory. Existing files are numbered by default. Back up valuable files before using in-place rename or overwrite. Keep the rename journal for recovery.

Known limits include cooperative cancellation inside native codecs, no animated image conversion, no encrypted PDF export, and limited preservation of interactive PDF structures. Inspect the output before sharing it. Page extraction cannot redact a document. The default profile retains paths until you clear history.

## 中文说明

本地测试版，适用于已安装 WebView2 的 Windows x64。程序未经签名，系统可能显示 SmartScreen 警告。校验值只能帮助发现文件变化，不能证明发布者身份。

安装包按当前用户安装。免安装压缩包解压后打开 DropKit.exe，两种方式共用本机的应用数据目录。视频和音频处理需在设置中选择可信的 ffmpeg.exe，同目录应有 ffprobe.exe。

建议先拖入一张测试图片，选择转换、预览并开始处理。JPEG 与 WebP 可调整质量，WebP 另有“无损 WebP”选项。默认在原文件旁的 DropKit 文件夹生成副本，遇到重名会追加序号。原地重命名前请备份并保留恢复映射。可在设置中清空历史。

暂不支持动画图片转换、加密 PDF 输出和完整保留交互式 PDF 结构。提取页面不能用于彻底删除敏感内容。部分编解码过程需等待当前步骤结束才能响应取消。
