import { Changes, FileFields, PdfFields, pageList, useMapping } from './documents'
import { MediaFields, mediaIssue } from './media'
import { useState, useEffect, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useForm } from 'react-hook-form'
import { ChevronLeft, Play, ListPlus, RotateCcw, Save, Eye } from 'lucide-react'
import type { Action, Options, Field, Plan, Policy, Preview, Spec } from './types'
import { api } from './services'
import { useApp, choose, navigate, set, one, save, run, refresh } from './store'
import { Destination, Modal, Select, Toggle } from './components'
import { Inputs } from './workspace'
import { bytes } from './i18n'

export type Change = (key: string, value: Field) => void
export function Num({
  name,
  o,
  change,
  min = 1,
  max = 32768,
  step = 1,
  unit = '',
}: {
  name: string
  o: Options
  change: Change
  min?: number
  max?: number
  step?: number
  unit?: string
}) {
  const { t } = useTranslation()
  return (
    <label>
      {t(name)} {unit}
      <input
        type="number"
        required
        value={String(o[name] ?? '')}
        min={min}
        max={max}
        step={step}
        onChange={(e) => change(name, e.target.value === '' ? null : e.target.valueAsNumber)}
      />
    </label>
  )
}
function ImageFields({
  action,
  change,
  advanced,
}: {
  action: Action
  change: Change
  advanced: boolean
}) {
  const { t } = useTranslation()
  const [ratio, setRatio] = useState('free')
  const o = action.options,
    tool = action.tool
  const files = useApp((s) => s.files)
  const alpha = files.some((f) => f.properties?.alpha === true)
  const jpegOut =
    o.format === 'jpeg' || (o.format === 'keep' && files.some((f) => f.mime === 'image/jpeg'))
  const webpOut =
    o.format === 'webp' || (o.format === 'keep' && files.some((f) => f.mime === 'image/webp'))
  const losslessWebp = !!o.webpLossless || tool === 'stripImage'
  const lossy = jpegOut || (webpOut && !losslessWebp)
  const bg = o.format === 'jpeg' || o.format === 'bmp'
  function sync(v: string, width: number) {
    if (v !== 'free') {
      const [a, b] = v.split(':').map(Number)
      change('height', Math.max(1, Math.round((width * b!) / a!)))
    }
  }
  return (
    <>
      {tool === 'resize' && (
        <>
          <Select
            label={t('fit')}
            value={String(o.fit)}
            options={['bounds', 'width', 'height', 'percent', 'exact', 'fill', 'crop']}
            onChange={(v) => {
              setRatio('free')
              change('fit', v)
            }}
          />
          {o.fit === 'crop' && (
            <>
              <Select
                label={t('ratio')}
                value={ratio}
                options={['free', '1:1', '4:3', '3:4', '16:9', '9:16']}
                onChange={(v) => {
                  setRatio(v)
                  sync(v, Number(o.width))
                }}
              />
              <div className="pair">
                <Num name="left" o={o} change={change} min={0} />
                <Num name="top" o={o} change={change} min={0} />
              </div>
            </>
          )}
          {o.fit === 'percent' ? (
            <Num name="percent" o={o} change={change} max={500} unit="%" />
          ) : (
            <div className="pair">
              {o.fit !== 'height' && (
                <Num
                  name="width"
                  o={o}
                  change={(k, v) => {
                    change(k, v)
                    sync(ratio, Number(v))
                  }}
                  unit="px"
                />
              )}
              {o.fit !== 'width' &&
                (ratio === 'free' ? (
                  <Num name="height" o={o} change={change} unit="px" />
                ) : (
                  <label>
                    {t('height')}
                    <output>{o.height} px</output>
                  </label>
                ))}
            </div>
          )}
          {o.fit !== 'crop' && (
            <Toggle
              text={t('upscale')}
              checked={!!o.upscale}
              onChange={(v) => change('upscale', v)}
            />
          )}
        </>
      )}
      {tool !== 'stripImage' && (
        <Select
          label={t('format')}
          value={String(o.format)}
          options={['keep', 'png', 'jpeg', 'webp', 'bmp']}
          onChange={(v) => {
            change('format', v)
            if (v !== 'jpeg' && v !== 'webp') change('targetKb', null)
          }}
        />
      )}
      {webpOut && tool !== 'stripImage' && (
        <Toggle
          text={t('webpLossless')}
          checked={!!o.webpLossless}
          onChange={(v) => {
            change('webpLossless', v)
            if (v) change('targetKb', null)
          }}
        />
      )}
      {lossy ? (
        <label>
          {t('quality')} · {o.quality}
          <input
            type="range"
            min="1"
            max="100"
            value={Number(o.quality)}
            onChange={(e) => change('quality', e.target.valueAsNumber)}
          />
        </label>
      ) : (
        <p>{t('lossless')}</p>
      )}
      {bg && (alpha || advanced) && (
        <div className="warning">
          <p>{t('transparent')}</p>
          <label>
            {t('background')}
            <input
              type="color"
              value={String(o.background ?? '#ffffff')}
              onChange={(e) => change('background', e.target.value)}
            />
          </label>
        </div>
      )}
      {advanced && (
        <>
          {(o.format === 'jpeg' || (o.format === 'webp' && !o.webpLossless)) && (
            <>
              <label>
                {t('targetKb')}
                <input
                  type="number"
                  min="1"
                  max="262144"
                  value={String(o.targetKb ?? '')}
                  onChange={(e) =>
                    change('targetKb', e.target.value ? e.target.valueAsNumber : null)
                  }
                />
              </label>
              <small>{t('targetHint')}</small>
            </>
          )}
          {tool !== 'stripImage' && (
            <Toggle
              text={t('keepExif')}
              checked={!!o.keepExif}
              onChange={(v) => change('keepExif', v)}
            />
          )}
          <Toggle
            text={t('allowColorLoss')}
            checked={!!o.allowColorLoss}
            onChange={(v) => change('allowColorLoss', v)}
          />
        </>
      )}
      <small>{t('privacyHint')}</small>
    </>
  )
}
export function Fields({
  action,
  update,
  advanced,
}: {
  action: Action
  update: (change: (a: Action) => Action) => void
  advanced: boolean
}) {
  const change: Change = (k, v) => update((a) => ({ ...a, options: { ...a.options, [k]: v } }))
  if ('algorithm' in action.options)
    return <FileFields action={action} change={change} advanced={advanced} />
  if ('degrees' in action.options) return <PdfFields action={action} change={change} />
  if ('codec' in action.options)
    return <MediaFields action={action} change={change} advanced={advanced} />
  return <ImageFields action={action} change={change} advanced={advanced} />
}
function normalize(a: Action): Action {
  if (['jpeg', 'bmp'].includes(String(a.options.format)) && a.options.background === null)
    return { ...a, options: { ...a.options, background: '#ffffff' } }
  return a
}
function ImagePreview({ plan, disabled }: { plan: Plan; disabled: boolean }) {
  const { t } = useTranslation()
  const path = useApp((s) => s.files[0]?.path)
  const [original, showOriginal] = useState<Preview>()
  const [encoded, put] = useState<{ signature: string; preview: Preview }>()
  const signature = JSON.stringify(plan.steps)
  const result = encoded?.signature === signature ? encoded.preview : original
  const [busy, loading] = useState(false)
  useEffect(() => {
    let live = true
    if (path)
      void run(async () => {
        const r = await api.preview(path, null)
        if (live) showOriginal(r)
      })
    return () => {
      live = false
    }
  }, [path])
  return (
    <>
      <div className="thumb">
        {result ? (
          <img alt={t(result.size ? 'after' : 'before')} src={result.thumbnail} />
        ) : (
          <span>{t('loading')}</span>
        )}
      </div>
      <div className="row between">
        <small>
          {t(result?.size ? 'after' : 'before')} · {t('firstOnly')}
        </small>
        {result?.size && (
          <small>
            {bytes(result.size)} · {String(result.data?.width)} × {String(result.data?.height)}
          </small>
        )}
      </div>
      <button
        type="button"
        disabled={disabled || busy || !path}
        onClick={() =>
          run(async () => {
            if (!path) return
            loading(true)
            try {
              put({ signature, preview: await api.preview(path, plan) })
            } finally {
              loading(false)
            }
          })
        }
      >
        <Eye />
        {busy ? t('loading') : t('preview')}
      </button>
    </>
  )
}
export function Runner({
  plan,
  children,
  invalid,
  reset,
  extra,
}: {
  plan: Plan
  children: ReactNode
  invalid?: string
  reset?: () => void
  extra?: ReactNode
}) {
  const { t } = useTranslation()
  const files = useApp((s) => s.files)
  const init = useApp((s) => s.init!)
  const [dir, directory] = useState(init.settings.directory)
  const [policy, conflict] = useState<Policy>(init.settings.policy)
  const [suffix, rename] = useState('')
  const [priority, prioritize] = useState('normal')
  const [busy, toggle] = useState(false)
  const first = plan.steps.find((s) => s.enabled)?.action
  const spec = init.tools.find((s) => s.id === first?.tool)
  const compatible = !!spec?.available && files.every((f) => f.recommended.includes(spec.id))
  const [passwords, unlock] = useState<Record<string, string>>({})
  const locked = spec?.category === 'pdf' ? files.filter((f) => f.properties?.locked) : []
  const inPlace = first?.tool === 'rename' && !!first.options.inPlace
  const map = first?.tool === 'rename' || first?.tool === 'classify'
  const readOnly =
    first?.tool === 'duplicates' || (first?.tool === 'checksum' && !first.options.export)
  const isFileTool = spec?.category === 'files'
  const request = {
    plan: { ...plan, steps: plan.steps.map((s) => ({ ...s, action: normalize(s.action) })) },
    files: files.map((f) => f.path),
    directory: inPlace || readOnly ? null : dir,
    policy: inPlace || readOnly || (map && policy === 'overwrite') ? ('number' as const) : policy,
    suffix: isFileTool ? '' : suffix,
    priority: priority === 'normal' ? 0 : priority === 'high' ? 3 : -3,
  }
  const mapping = useMapping(map && compatible && files.length ? request : undefined)
  const mediaError = mediaIssue(plan, init.media, files)
  const requiresPair = first?.tool === 'audioJoin' || first?.tool === 'pdfMerge'
  const reason = !files.length
    ? t('empty')
    : mediaError
      ? t(mediaError)
      : !compatible
        ? t('incompatible')
        : requiresPair && files.length < 2
          ? t('needsTwo')
          : (invalid ??
            (locked.some((f) => !passwords[f.path])
              ? t('Encrypted')
              : mapping?.err
                ? t(mapping.err.code)
                : mapping && !mapping.rows
                  ? t('loading')
                  : inPlace && mapping?.rows?.every((m) => m.source === m.target)
                    ? t('unchanged')
                    : ''))
  async function submit(immediate: boolean) {
    if (busy || reason) return
    toggle(true)
    try {
      await api.submit(request, Object.fromEntries(locked.map((f) => [f.path, passwords[f.path]!])))
      unlock({})
      await refresh()
      if (immediate) navigate('queue')
    } finally {
      toggle(false)
    }
  }
  return (
    <form
      className="editor"
      onSubmit={(e) => {
        e.preventDefault()
        const primary = (e.nativeEvent as SubmitEvent).submitter?.id !== 'enqueue'
        void run(() => submit(primary))
      }}
    >
      <div className="scroll">
        <Inputs reorder={spec?.group} />
        <div className="columns">
          <section className="panel stack">
            {children}
            {locked.map((f) => (
              <label key={f.path}>
                {t('password')} · {f.name}
                <input
                  type="password"
                  maxLength={128}
                  autoComplete="off"
                  value={passwords[f.path] ?? ''}
                  onChange={(e) => unlock({ ...passwords, [f.path]: e.target.value })}
                />
              </label>
            ))}
          </section>
          <section className="panel stack">
            <h2>{t('output')}</h2>
            {first && spec?.preview && compatible && files.length > 0 && (
              <ImagePreview key={files[0]?.path} plan={request.plan} disabled={!!reason} />
            )}
            {readOnly && <p>{t('readOnly')}</p>}
            {!readOnly && !inPlace && (
              <Destination
                directory={dir}
                policy={request.policy}
                allowOverwrite={!map}
                change={(d, p) => {
                  directory(d)
                  conflict(p)
                }}
              />
            )}
            <Changes state={mapping} />
            <div className="pair">
              {!isFileTool && (
                <label>
                  {t('suffix')}
                  <input maxLength={60} value={suffix} onChange={(e) => rename(e.target.value)} />
                </label>
              )}
              <Select
                label={t('priority')}
                value={priority}
                options={['low', 'normal', 'high']}
                onChange={prioritize}
              />
            </div>
          </section>
        </div>
      </div>
      <div className="actionbar row">
        {reset && (
          <button type="button" onClick={reset}>
            <RotateCcw />
            {t('reset')}
          </button>
        )}
        {extra}
        <span className="grow hint" role="status">
          {reason}
        </span>
        <button id="enqueue" disabled={!!reason || busy}>
          <ListPlus />
          {t('enqueue')}
        </button>
        <button className="primary" disabled={!!reason || busy}>
          <Play />
          {t('start')}
        </button>
      </div>
    </form>
  )
}
function SavePreset({ action, close }: { action: Action; close: () => void }) {
  const { t } = useTranslation()
  const { register, handleSubmit } = useForm<{ name: string }>()
  const presets = useApp((s) => s.init!.settings.presets)
  return (
    <Modal title={t('savePreset')} onClose={close}>
      <form
        className="stack"
        onSubmit={handleSubmit(async ({ name }) => {
          if (name.trim()) {
            await save({ presets: { ...presets, [name.trim()]: action } })
            close()
          }
        })}
      >
        <label>
          {t('name')}
          <input required maxLength={64} {...register('name', { required: true })} />
        </label>
        <button className="primary">{t('save')}</button>
      </form>
    </Modal>
  )
}
export function Editor({ spec, action }: { spec: Spec; action: Action }) {
  const { t } = useTranslation()
  const [advanced, show] = useState(false)
  const [dialog, open] = useState(false)
  const presets = useApp((s) => s.init!.settings.presets)
  const names = Object.keys(presets).filter((k) => presets[k]?.tool === spec.id)
  const selected = useApp((s) => s.files)
  const invalid =
    (action.tool === 'pdfMerge' && (selected.length < 2 || selected.length > 128)) ||
    (spec.category === 'pdf' &&
      selected.some((f) => {
        const n = Number(f.properties?.pages ?? 0)
        const seq = pageList(String(action.options.pages), n)
        return (
          (f.properties?.encrypted && !action.options.plainOutput) ||
          (f.properties?.signed && !action.options.acceptSignature) ||
          (n > 0 && (!seq.length || (action.tool === 'pdfReorder' && seq.length !== n)))
        )
      })) ||
    (action.tool === 'audioJoin' && (selected.length < 2 || selected.length > 64)) ||
    (Number(action.options.end) > 0 &&
      Number(action.options.end) <= Number(action.options.start)) ||
    Object.entries(action.options).some(
      ([k, v]) => v === null && ['width', 'height', 'top', 'left', 'percent'].includes(k),
    )
  return (
    <>
      <Runner
        plan={one(action)}
        invalid={invalid ? t('invalid') : undefined}
        reset={() => choose(spec)}
        extra={
          <button type="button" onClick={() => open(true)}>
            <Save />
            {t('savePreset')}
          </button>
        }
      >
        <div className="row between">
          <h2>{t('options')}</h2>
          {(spec.category === 'image' ||
            spec.category === 'video' ||
            spec.category === 'audio' ||
            spec.id === 'rename') && (
            <Toggle text={t('advanced')} checked={advanced} onChange={show} />
          )}
        </div>
        {!!names.length && (
          <Select
            label={t('preset')}
            raw
            value=""
            options={['', ...names]}
            onChange={(k) => {
              if (presets[k]) set({ action: presets[k] })
            }}
          />
        )}
        <Fields
          action={action}
          advanced={advanced}
          update={(fn) => set((s) => ({ action: fn(s.action!) }))}
        />
      </Runner>
      {dialog && <SavePreset action={action} close={() => open(false)} />}
    </>
  )
}
export function Back() {
  const { t } = useTranslation()
  return (
    <button
      className="icon"
      aria-label={t('back')}
      title={t('back')}
      onClick={() => navigate('home')}
    >
      <ChevronLeft />
    </button>
  )
}
