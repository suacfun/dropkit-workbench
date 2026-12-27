import { useRef, useState, useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { ArrowLeft, ArrowRight, Clipboard } from 'lucide-react'
import { useVirtualizer } from '@tanstack/react-virtual'
import { z } from 'zod'
import type { Action, Problem, Request, Task } from './types'
import { Select, Toggle, Issue, IconButton } from './components'
import { useApp, run, displayName } from './store'
import { api } from './services'
import { bytes } from './i18n'
import { Metadata } from './metadata'
import { Num, type Change } from './editor'

export function pageList(text: string, n: number) {
  if (!n || n > 10000) return []
  if (!text.trim()) return Array.from({ length: n }, (_, i) => i + 1)
  const pages: number[] = []
  for (const block of text.split(',')) {
    if (!/^\s*\d+\s*(-\s*\d+\s*)?$/.test(block)) return []
    const [a, b] = block.split('-').map(Number)
    if (!a || a > n || (b !== undefined && (b < 1 || b > n))) return []
    const end = b ?? a
    for (let i = 0; i <= Math.abs(end - a); i++) {
      pages.push(a + (end < a ? -i : i))
      if (pages.length > n) return []
    }
  }
  return new Set(pages).size === pages.length ? pages : []
}
function Pages({ pages, change }: { pages: number[]; change: Change }) {
  const { t } = useTranslation()
  const drag = useRef(-1)
  const save = (arr: number[]) => change('pages', arr.join(','))
  function move(a: number, b: number) {
    if (a < 0 || b < 0 || b >= pages.length) return
    const seq = pages.slice()
    const v = seq.splice(a, 1)[0]
    if (v) {
      seq.splice(b, 0, v)
      save(seq)
    }
  }
  return (
    <>
      <div className="row between">
        <small>{t('pageOrder')}</small>
        <button type="button" onClick={() => save(pages.slice().reverse())}>
          {t('reverse')}
        </button>
      </div>
      <div className="page-order">
        {pages.map((p, i) => (
          <div
            key={p}
            data-page={i}
            onPointerDown={(e) => {
              if ((e.target as HTMLElement).closest('button')) return
              drag.current = i
              e.currentTarget.setPointerCapture(e.pointerId)
            }}
            onPointerUp={(e) => {
              const target = document
                .elementFromPoint(e.clientX, e.clientY)
                ?.closest<HTMLElement>('[data-page]')
              if (target && drag.current >= 0) move(drag.current, Number(target.dataset.page))
              drag.current = -1
            }}
            onPointerCancel={() => {
              drag.current = -1
            }}
            className="row"
          >
            <IconButton label={t('up') + ' ' + p} disabled={!i} onClick={() => move(i, i - 1)}>
              <ArrowLeft />
            </IconButton>
            {p}
            <IconButton
              label={t('down') + ' ' + p}
              disabled={i === pages.length - 1}
              onClick={() => move(i, i + 1)}
            >
              <ArrowRight />
            </IconButton>
          </div>
        ))}
      </div>
    </>
  )
}
export function PdfFields({ action, change }: { action: Action; change: Change }) {
  const { t } = useTranslation()
  const files = useApp((s) => s.files)
  const { tool, options: o } = action
  const n = Number(files[0]?.properties?.pages ?? 0)
  const seq = pageList(String(o.pages), n)
  return (
    <>
      {tool === 'pdfMerge' ? (
        <p>{t('pdfMergeHint')}</p>
      ) : (
        <label>
          {t('pdfSequence')}
          <input
            type="text"
            maxLength={8192}
            value={String(o.pages)}
            onChange={(e) => change('pages', e.target.value)}
          />
        </label>
      )}
      {tool === 'pdfReorder' && n > 0 && n <= 200 && seq.length === n && (
        <Pages pages={seq} change={change} />
      )}
      {tool === 'pdfRotate' && (
        <Select
          raw
          label={t('degrees')}
          value={String(o.degrees)}
          options={['90', '180', '270']}
          onChange={(v) => change('degrees', Number(v))}
        />
      )}
      {tool === 'pdfSplit' && <Num o={o} change={change} name="chunk" max={10000} />}
      {files.some((f) => f.properties?.signed || f.properties?.locked) && (
        <div className="warning">
          <Toggle
            text={t('signWarning')}
            checked={!!o.acceptSignature}
            onChange={(v) => change('acceptSignature', v)}
          />
        </div>
      )}
      {files.some((f) => f.properties?.encrypted) && (
        <div className="warning">
          <Toggle
            text={t('plainOutput')}
            checked={!!o.plainOutput}
            onChange={(v) => change('plainOutput', v)}
          />
        </div>
      )}
      {tool !== 'pdfRotate' && <small>{t('pdfStructure')}</small>}
    </>
  )
}
export function FileFields({
  action,
  change,
  advanced,
}: {
  action: Action
  change: Change
  advanced: boolean
}) {
  const { t } = useTranslation()
  const { tool, options: o } = action
  const workflow = useApp((s) => s.page === 'workflow')
  const toggle = (key: string, label = key) => (
    <Toggle text={t(label)} checked={!!o[key]} onChange={(v) => change(key, v)} />
  )
  const input = (key: string) => (
    <label>
      {t(key)}
      <input
        maxLength={128}
        value={String(o[key] ?? '')}
        onChange={(e) => change(key, e.target.value)}
      />
    </label>
  )
  if (tool === 'duplicates') return <p>{t('noDeletes')}</p>
  if (tool === 'checksum')
    return (
      <>
        <Select
          label={t('algorithm')}
          value={String(o.algorithm)}
          options={['sha256', 'blake3', 'sha512', 'md5']}
          onChange={(v) => change('algorithm', v)}
        />
        {o.algorithm === 'md5' && <p className="warning">{t('md5Warning')}</p>}
        {input('expected')}
        {toggle('export', 'exportHashes')}
      </>
    )
  if (tool === 'classify')
    return (
      <>
        <Select
          label={t('rule')}
          value={String(o.rule)}
          options={['extension', 'type', 'created', 'modified', 'size', 'custom']}
          onChange={(v) => change('rule', v)}
        />
        {o.rule === 'custom' && (
          <>
            {input('find')}
            {input('category')}
            {toggle('regex')}
            {toggle('insensitive')}
          </>
        )}
        {o.rule === 'size' && <small>{t('groupHint')}</small>}
      </>
    )
  return (
    <>
      <div className="pair">
        {input('prefix')}
        {input('suffix')}
      </div>
      <div className="pair">
        {input('find')}
        {input('replace')}
      </div>
      <div className="pair">
        {toggle('insensitive')}
        {toggle('regex')}
      </div>
      {toggle('sequence')}
      {o.sequence && (
        <div className="pair">
          <label>
            {t('startNumber')}
            <input
              type="number"
              required
              min="0"
              max="999999999"
              value={String(o.start ?? '')}
              onChange={(e) =>
                change('start', e.target.value === '' ? null : e.target.valueAsNumber)
              }
            />
          </label>
          <Num name="digits" min={0} max={9} o={o} change={change} />
        </div>
      )}
      {toggle('date', 'datePrefix')}
      {advanced && (
        <>
          <Select
            label={t('casing')}
            value={String(o.casing)}
            options={['keep', 'upper', 'lower']}
            onChange={(v) => change('casing', v)}
          />
          {!workflow && input('extension')}
        </>
      )}
      {!workflow && toggle('inPlace')}
      {!!o.inPlace && <p className="warning">{t('inPlaceWarning')}</p>}
    </>
  )
}
export interface Mapping {
  source: string
  target: string
}
function MapList({ rows }: { rows: Mapping[] }) {
  const ref = useRef<HTMLDivElement>(null)
  const v = useVirtualizer({
    count: rows.length,
    getScrollElement: () => ref.current,
    estimateSize: () => 52,
    overscan: 4,
  })
  return (
    <div className="list" ref={ref} style={{ height: Math.min(rows.length, 5) * 52 }}>
      <div style={{ position: 'relative', height: v.getTotalSize() }}>
        {v.getVirtualItems().map((r) => {
          const m = rows[r.index]!
          return (
            <div
              key={r.key}
              className="mapping"
              style={{ transform: 'translateY(' + r.start + 'px)' }}
            >
              <small title={m.source}>{displayName(m.source)}</small>
              <strong title={m.target}>→ {m.target}</strong>
            </div>
          )
        })}
      </div>
    </div>
  )
}
export function useMapping(request: Request | undefined) {
  const key = JSON.stringify(request)
  const [value, change] = useState<{ key: string; rows?: Mapping[]; err?: Problem }>()
  useEffect(() => {
    if (!key) return
    let live = true
    const timer = setTimeout(() => {
      void api.mapping(JSON.parse(key) as Request).then(
        (rows) => {
          if (live) change({ key, rows })
        },
        (err: Problem) => {
          if (live) change({ key, err })
        },
      )
    }, 240)
    return () => {
      live = false
      clearTimeout(timer)
    }
  }, [key])
  if (!key) return undefined
  return value?.key === key ? value : { key }
}
export function Changes({ state }: { state: ReturnType<typeof useMapping> }) {
  const { t } = useTranslation()
  if (!state) return null
  return (
    <>
      <h2>{t('mapPreview')}</h2>
      {state.err ? (
        <Issue problem={state.err} />
      ) : state.rows ? (
        <MapList rows={state.rows} />
      ) : (
        <small>{t('loading')}</small>
      )}
    </>
  )
}
const dataSchema = z.object({
  groups: z
    .array(z.object({ files: z.array(z.string()), digest: z.string(), size: z.number() }))
    .optional(),
  hashes: z
    .array(z.object({ file: z.string(), digest: z.string(), matched: z.boolean().nullable() }))
    .optional(),
  bytes: z.number().optional(),
  journal: z.string().optional(),
  mapping: z.array(z.object({ source: z.string(), target: z.string() })).optional(),
})
export function ResultData({ task }: { task: Task }) {
  const { t } = useTranslation()
  const [copied, mark] = useState('')
  const raw = task.outcome.data
  const result = dataSchema.safeParse(raw)
  if (!result.success || !Object.keys(result.data).length) return <Metadata value={raw} />
  const d = result.data
  return (
    <>
      {d.journal && (
        <label>
          {t('journal')}
          <code>{d.journal}</code>
        </label>
      )}
      {d.mapping && <MapList rows={d.mapping} />}
      {d.groups && (
        <>
          <strong>
            {t('groups')} · {d.groups.length} / {t('redundant')} · {bytes(d.bytes ?? 0)}
          </strong>
          {d.groups.length === 0 && <p>{t('emptyDuplicates')}</p>}
          {d.groups.map((g, i) => (
            <details key={g.digest}>
              <summary>
                #{i + 1} · {g.files.length} × {bytes(g.size)}
              </summary>
              <code>{g.files.join('\n')}</code>
            </details>
          ))}
        </>
      )}
      {d.hashes?.map((h) => (
        <div key={h.file} className="stack">
          <strong>{displayName(h.file)}</strong>
          <code>{h.digest}</code>
          <div className="row">
            {h.matched !== null && (
              <strong className={h.matched ? 'Completed' : 'Failed'}>
                {t(h.matched ? 'match' : 'mismatch')}
              </strong>
            )}
            <button
              onClick={() =>
                run(async () => {
                  await navigator.clipboard.writeText(h.digest)
                  mark(h.file)
                })
              }
            >
              <Clipboard />
              {t(copied === h.file ? 'copied' : 'copyHash')}
            </button>
          </div>
        </div>
      ))}
    </>
  )
}
