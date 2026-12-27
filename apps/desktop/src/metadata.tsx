import { Fragment } from 'react'
import { useTranslation } from 'react-i18next'
import { duration } from './i18n'

const fields = [
  'title',
  'format',
  'container',
  'width',
  'height',
  'color',
  'alpha',
  'animated',
  'icc',
  'orientation',
  'quality',
  'duration',
  'videoCodec',
  'pixelFormat',
  'bitrate',
  'fps',
  'colorTransfer',
  'hdr',
  'rotation',
  'subtitles',
  'pages',
  'pagePt',
  'version',
  'encrypted',
  'signed',
  'form',
] as const
function printable(v: unknown) {
  return typeof v === 'string' || typeof v === 'number' ? String(v) : '—'
}

export function Metadata({ value }: { value: unknown }) {
  const { t, i18n } = useTranslation()
  if (!value || typeof value !== 'object') return null
  const data = value as Record<string, unknown>
  const number = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 2 })
  const display = (k: string, v: unknown) => {
    if (typeof v === 'boolean') return t(v ? 'yes' : 'no')
    if (k === 'duration' && typeof v === 'number')
      return duration(v * 1000) + ' · ' + number.format(v) + ' s'
    if (k === 'bitrate' && Number(v) > 0) return number.format(Number(v) / 1000) + ' kb/s'
    if (k === 'pagePt' && Array.isArray(v)) return v.map(printable).join(' × ') + ' pt'
    if (k === 'rotation') return printable(v) + '°'
    if (k === 'fps' && typeof v === 'string') {
      const [a, b] = v.split('/').map(Number)
      return a && b ? number.format(a / b) + ' fps' : '—'
    }
    if (k === 'format') return printable(v).toUpperCase()
    return typeof v === 'number' ? number.format(v) : printable(v)
  }
  const exif = data.exif && typeof data.exif === 'object' ? Object.entries(data.exif) : []
  const tracks = Array.isArray(data.tracks) ? data.tracks : []
  return (
    <>
      <dl className="metadata">
        {fields.map((k) => {
          const v = data[k]
          if (v == null || v === '' || ((k === 'width' || k === 'height') && !v)) return null
          return (
            <Fragment key={k}>
              <dt>{t('metadata.' + k)}</dt>
              <dd>{display(k, v)}</dd>
            </Fragment>
          )
        })}
        {tracks.map((track: Record<string, unknown>, i: number) => (
          <Fragment key={i}>
            <dt>
              {t('track')} {i + 1}
            </dt>
            <dd>
              {[
                printable(track.codec).toUpperCase(),
                track.language && printable(track.language),
                track.channels && printable(track.channels) + ' ch',
                track.sampleRate && printable(track.sampleRate) + ' Hz',
              ]
                .filter(Boolean)
                .join(' · ')}
            </dd>
          </Fragment>
        ))}
      </dl>
      {!!exif.length && (
        <details>
          <summary>EXIF · {exif.length}</summary>
          <dl className="metadata">
            {exif.map(([k, v]) => (
              <Fragment key={k}>
                <dt>{k}</dt>
                <dd>{printable(v)}</dd>
              </Fragment>
            ))}
          </dl>
        </details>
      )}
    </>
  )
}
