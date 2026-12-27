import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useApp, set, run, get } from './store'
import { api } from './services'
import { Select, Toggle } from './components'
import { Num, type Change } from './editor'
import type { Action, Media, FileInfo, Plan } from './types'
import { bytes } from './i18n'

export function Engines() {
  const { t } = useTranslation()
  const media = useApp((s) => s.init!.media)
  const [busy, pending] = useState(false)
  const configure = (mode: Parameters<typeof api.configure>[0]) =>
    run(async () => {
      pending(true)
      try {
        const init = await api.configure(mode)
        set({ init })
        const paths = get().files.map((f) => f.path)
        const files = []
        for (let i = 0; i < paths.length; i += 32)
          files.push(...(await api.inspect(paths.slice(i, i + 32))).files)
        if (
          paths.join('\n') ===
          get()
            .files.map((f) => f.path)
            .join('\n')
        )
          set({ files })
      } finally {
        pending(false)
      }
    })
  return (
    <section className="panel stack">
      <h2>{t('mediaEngine')}</h2>
      <p>{t('mediaIntro')}</p>
      {media && (
        <>
          <code>{media.identity.directory}</code>
          <small>
            {media.ffmpeg}
            <br />
            {media.ffprobe}
          </small>
          <details>
            <summary>
              {t('encoders')} ({media.encoders.length})
            </summary>
            <code>
              FFmpeg SHA-256 · {media.identity.ffmpegHash}
              <br />
              FFprobe SHA-256 · {media.identity.ffprobeHash}
            </code>
            <p>{media.encoders.join(', ')}</p>
          </details>
        </>
      )}
      <div className="row">
        <button className="primary" disabled={busy} onClick={() => configure('choose')}>
          {t(busy ? 'engineBusy' : 'chooseEngine')}
        </button>
        {media && (
          <>
            <button disabled={busy} onClick={() => configure('check')}>
              {t('checkEngine')}
            </button>
            <button disabled={busy} onClick={() => configure('forget')}>
              {t('forget')}
            </button>
          </>
        )}
      </div>
      <small>{t('mediaSource')}</small>
    </section>
  )
}
export function mediaIssue(plan: Plan, media: Media | null, files: FileInfo[]) {
  const active = plan.steps.filter((s) => s.enabled)
  for (const [
    i,
    {
      action: { tool, options: o },
    },
  ] of active.entries()) {
    if (!('codec' in o)) continue
    if (!media) return 'EngineNotFound'
    const fmt = String(o.format)
    const tracks = files.map((f) =>
      Array.isArray(f.properties?.tracks) ? f.properties.tracks.length : 0,
    )
    const required = i === 0 && tracks.some((n) => n > 0)
    const fast = tool === 'videoTrim' && o.fast
    if (tool === 'gif') {
      if (!media.gif) return 'mediaMismatch'
      if (
        Number(o.end) > 0 &&
        Number(o.end) - Number(o.start) > 90 &&
        (!files.length ||
          i > 0 ||
          files.some((f) => Number(f.properties?.duration ?? o.end) - Number(o.start) > 90))
      )
        return 'gifRange'
    } else if (tool.startsWith('video')) {
      const support = media.videoFormats.find((f) => f.name === fmt)
      if (
        !support ||
        (!fast &&
          (!support.video.length ||
            (o.codec !== 'auto' && !support.video.includes(String(o.codec))) ||
            (required &&
              (!support.audio.length ||
                (o.audioCodec !== 'auto' && !support.audio.includes(String(o.audioCodec)))))))
      )
        return 'mediaMismatch'
    } else if (fmt !== 'copy' && !media.audioFormats.includes(fmt)) return 'mediaMismatch'
    if (i === 0 && tool === 'extract' && tracks.some((n) => !n)) return 'noAudio'
    if (
      i === 0 &&
      (tool.endsWith('Trim') || tool === 'gif') &&
      files.some(
        (f) =>
          Number(f.properties?.duration) > 0 && Number(o.start) >= Number(f.properties?.duration),
      )
    )
      return 'clipRange'
  }
  return ''
}
export function MediaFields({
  action,
  change,
  advanced,
}: {
  action: Action
  change: Change
  advanced: boolean
}) {
  const { t } = useTranslation()
  const media = useApp((s) => s.init!.media)
  const src = useApp((s) => s.files[0]?.properties)
  const { tool, options: o } = action
  if (!media) return <p>{t('EngineNotFound')}</p>
  const video = tool.startsWith('video')
  const gif = tool === 'gif'
  const hasTime = tool.endsWith('Trim') || gif
  const fast = tool === 'videoTrim' && o.fast
  const length = Number(src?.duration ?? 0)
  const tracks = Array.isArray(src?.tracks) ? src.tracks.length : 0
  const current = media.videoFormats.find((f) => f.name === o.format)
  const codecs = current?.video ?? []
  const audioCodecs = current?.audio ?? []
  const modes = media.videoFormats
    .filter((f) => fast || (f.video.length > 0 && (!tracks || f.audio.length > 0)))
    .map((f) => f.name)
  const formats = video
    ? modes
    : tool === 'extract' || tool === 'stripAudio'
      ? [...media.audioFormats, 'copy']
      : media.audioFormats
  const seconds = hasTime
    ? Math.max(0, Math.min(length, Number(o.end) || length) - Number(o.start))
    : length
  const size = seconds * (Number(o.videoKbps) + (tracks ? Number(o.audioKbps) : 0)) * 125
  const lossless = ['wav', 'flac', 'copy'].includes(String(o.format))
  const impliedCodec = o.audioCodec === 'auto' ? audioCodecs[0] : o.audioCodec
  return (
    <>
      {tool === 'audioJoin' && <p>{t('joinHint')}</p>}
      {hasTime && (
        <>
          <div className="pair">
            {['start', 'end'].map((k) => (
              <label key={k}>
                {t(k + 'Sec')}
                <input
                  required
                  type="number"
                  min="0"
                  max="864000"
                  step="0.001"
                  value={String(o[k] ?? '')}
                  onChange={(e) => change(k, e.target.value === '' ? null : e.target.valueAsNumber)}
                />
                {length > 0 && (
                  <input
                    type="range"
                    aria-label={t(k + 'Sec')}
                    max={length}
                    step="0.01"
                    value={k === 'end' && !o[k] ? length : Number(o[k])}
                    onChange={(e) => change(k, e.target.valueAsNumber)}
                  />
                )}
              </label>
            ))}
          </div>
          {tool === 'videoTrim' && (
            <Toggle text={t('fastTrim')} checked={!!o.fast} onChange={(v) => change('fast', v)} />
          )}
          {fast && <p className="warning">{t('keyframes')}</p>}
        </>
      )}
      {!gif && (
        <Select
          label={t('format')}
          value={String(o.format)}
          options={formats}
          onChange={(v) => {
            change('format', v)
            change('codec', 'auto')
            change('audioCodec', 'auto')
          }}
        />
      )}
      {gif && (
        <>
          <div className="pair">
            <Num name="width" o={o} change={change} min={16} max={1920} />
            <Num name="fps" o={o} change={change} max={60} />
          </div>
          {advanced && (
            <>
              <Toggle
                text={t('allowHdrLoss')}
                checked={!!o.allowHdrLoss}
                onChange={(v) => change('allowHdrLoss', v)}
              />
              <Num name="colors" o={o} change={change} min={4} max={256} />
              <Num name="loops" o={o} change={change} min={-1} max={32767} />
              <Select
                label={t('dither')}
                raw
                value={String(o.dither)}
                options={['sierra2_4a', 'none', 'bayer', 'floyd_steinberg']}
                onChange={(v) => change('dither', v)}
              />
            </>
          )}
        </>
      )}
      {tool === 'volume' && (
        <label>
          {t('gain')}
          <input
            type="number"
            step="0.01"
            min="0"
            max="8"
            required
            value={String(o.volume ?? '')}
            onChange={(e) =>
              change('volume', e.target.value === '' ? null : e.target.valueAsNumber)
            }
          />
        </label>
      )}
      {video && !fast && (
        <>
          <Select
            label={t('presetQuality')}
            value={String(o.quality)}
            options={['high', 'balanced', 'small', 'custom']}
            onChange={(v) => change('quality', v)}
          />
          {o.quality === 'custom' && (
            <>
              <div className="pair">
                <Num name="crf" o={o} change={change} min={0} max={51} />
                <Num name="videoKbps" o={o} change={change} min={0} max={200000} />
              </div>
              {size > 0 &&
                Number(o.videoKbps) > 0 &&
                !['flac', 'pcm_s16le'].includes(String(impliedCodec)) && (
                  <small>
                    {t('estimate')} · {bytes(size * 0.85)} – {bytes(size * 1.15)}
                  </small>
                )}
            </>
          )}
          <small>{t('crfHint')}</small>
          {advanced && (
            <>
              <Select
                label={t('codec')}
                value={String(o.codec)}
                options={['auto', ...codecs]}
                onChange={(v) => change('codec', v)}
              />
              {(tracks > 0 || !src) && audioCodecs.length > 0 && (
                <Select
                  label={t('audioCodec')}
                  value={String(o.audioCodec)}
                  options={['auto', ...audioCodecs]}
                  onChange={(v) => change('audioCodec', v)}
                />
              )}
              {o.format !== 'webm' && o.codec !== 'libvpx-vp9' && (
                <Select
                  label={t('preset')}
                  value={String(o.preset)}
                  options={['veryfast', 'fast', 'medium', 'slow']}
                  onChange={(v) => change('preset', v)}
                />
              )}
              <div className="pair">
                <Num name="width" o={o} change={change} min={0} max={8192} />
                <Num name="fps" o={o} change={change} min={0} max={240} />
              </div>
              <small>{t('valueZero')}</small>
              <Toggle
                text={t('allowHdrLoss')}
                checked={!!o.allowHdrLoss}
                onChange={(v) => change('allowHdrLoss', v)}
              />
            </>
          )}
        </>
      )}
      {tracks > 1 && !gif && tool !== 'audioJoin' && (
        <Select
          label={t('track')}
          raw
          value={String(Number(o.track) + 1)}
          options={Array.from({ length: tracks }, (_, i) => String(i + 1))}
          onChange={(v) => change('track', Number(v) - 1)}
        />
      )}
      {advanced &&
        !gif &&
        !fast &&
        !lossless &&
        (!video ||
          ((tracks > 0 || !src) && !['flac', 'pcm_s16le'].includes(String(impliedCodec)))) && (
          <Num name="audioKbps" o={o} change={change} min={32} max={512} />
        )}
      {video && Number(src?.subtitles) > 0 && (
        <Toggle
          text={t('subtitles')}
          checked={!!o.subtitles}
          onChange={(v) => change('subtitles', v)}
        />
      )}
    </>
  )
}
