# Phase 2 • Local media

Re-read the architecture, repository instructions and roadmap, checked Git and ran cargo test --workspace --locked on the Phase 1 commit. All ten Rust tests passed.

## Changes

- crates/dropkit-engine/src/media.rs inspects engine capabilities, stream metadata and durations, maps safe codec/container options and verifies generated files. process.rs launches argument arrays with restricted demuxers/protocols, no standard input, bounded diagnostic capture and timeouts. On Windows it starts suspended and joins a kill-on-close Job Object before resuming. The engine picker requires both exact executable names, native confirmation, SHA-256 pinning and a second check on restart.
- Added ten registry actions for video, GIF and audio. Options live in apps/desktop/src/media.tsx. FFmpeg emits out_time_us, and the UI receives measured progress only if a duration exists. Other stages are indeterminate. See [Windows Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) and [FFmpeg formats](https://ffmpeg.org/ffmpeg-formats.html).
- Verified on Windows with cargo test -p dropkit-engine --test media -- --include-ignored after setting DROPKIT_TEST_MEDIA to a reviewed bin directory. Both tests passed in 14.99 s. Generated color bars and a 440 Hz test signal. Decoded MP4, MKV, MOV, WebM, GIF, MP3, WAV, FLAC, OGG and AAC. Checked exact/fast trim, extraction, audio joining, volume, metadata, invalid engines and options, cancellation and corrupt media. The separate Windows process-tree test launched a long-lived descendant and confirmed cancellation terminated it.
- npm run build and the custom-protocol debug build passed. In the real webview selected the engine through Windows, approved its path, dropped a 640×360 video and emitted an H.264/AAC MKV of 316532 bytes and an MP3 of 61005 bytes. ffprobe measured 3.021 s and 3.000 s respectively. ffmpeg -xerror decoded both and ffplay -autoexit returned 0 using dummy video and audio drivers. No claim of subjective audiovisual review.
- Limits include one selected audio track, subtitle stream copy subject to container compatibility, no hardware encoding, no HDR tone mapping, one trusted bin folder and 90 s GIFs. Quality mode does not promise a size. Next, integrate PDF object editing and safe file operations.

## Test-only engine provenance

[FFmpeg download list](https://ffmpeg.org/download.html) links to [Gyan builds](https://www.gyan.dev/ffmpeg/builds/). Retrieved ffmpeg-9.1-essentials_build.zip from the release essentials redirect and compared its SHA-256 with the provider's checksum before extraction. See [build configuration](ffmpeg-build.txt).

| Component | SHA-256 |
|---|---|
| ZIP | b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd |
| ffmpeg.exe | ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07 |
| ffprobe.exe | df0199f606faa88e9ad192732a7c3987acfb647663534c297772e17730611a08 |
| ffplay.exe | b548206c6ecfef75675816c04eda3ca7414dea31ce02ddfc016fd804e0c6a897 |

The selected build enables GPL and version 3. It is excluded from source and installers. FFmpeg's default LGPL terms can change with build flags and linked libraries. Before any distribution determine the exact license, preserve notices, satisfy source and applicable relinking requirements, and review codec patents for target jurisdictions. See [upstream guidance](https://ffmpeg.org/legal.html). No redistribution approved.
