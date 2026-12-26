import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useApp, set, run, get } from './store'
import { api } from './services'
import { Select, Toggle } from './components'
import { Num, type Change } from './editor'
import type { Action } from './types'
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
  const codecs = media.videoEncoders.filter((e) =>
    o.format === 'webm' ? e === 'libvpx-vp9' : o.format === 'mkv' || e !== 'libvpx-vp9',
  )
  const modes = ['mp4', 'mov', 'mkv', 'webm'].filter((f) =>
    fast || f === 'webm'
      ? fast || media.videoEncoders.includes('libvpx-vp9')
      : media.videoEncoders.some((e) => e !== 'libvpx-vp9'),
  )
  const formats = video
    ? modes
    : tool === 'extract'
      ? [...media.audioFormats, 'copy']
      : media.audioFormats
  const size = length * (Number(o.videoKbps) + (tracks ? Number(o.audioKbps) : 0)) * 125
  const lossless = ['wav', 'flac', 'copy'].includes(String(o.format))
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
              {size > 0 && Number(o.videoKbps) > 0 && (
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
      {advanced && !gif && !fast && !lossless && (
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
