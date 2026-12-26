import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import {
  ArrowDown,
  ArrowUp,
  Copy,
  FileInput,
  FileOutput,
  GripVertical,
  Plus,
  Save,
  Trash2,
  X,
} from 'lucide-react'
import { api } from './services'
import { Fields, Runner } from './editor'
import { IconButton, Modal } from './components'
import { get, set, save, run, useApp, report } from './store'
import type { Plan, Step, Spec } from './types'
export function moveStep(steps: Step[], from: number, to: number) {
  if (from < 0 || from >= steps.length || to < 0 || to >= steps.length) return steps
  const next = steps.slice()
  const item = next.splice(from, 1)[0]!
  next.splice(to, 0, item)
  return next
}
export function compatibility(plan: Plan, tools: Spec[]) {
  const active = plan.steps.filter((s) => s.enabled)
  if (!active.length) return 'needsStep'
  if (!plan.name.trim()) return 'flowName'
  let prev: Spec | undefined
  for (const step of active) {
    const spec = tools.find((t) => t.id === step.action.tool)
    if (!spec) return 'UnsupportedFormat'
    if (!spec.available) return 'EngineNotFound'
    if (
      prev &&
      (!prev.output || !spec.inputs.includes(prev.output) || (spec.group && spec.id !== 'rename'))
    )
      return 'Incompatible'
    if (spec.id === 'rename' && step.action.options.inPlace) return 'Unauthorized'
    prev = spec
  }
  return ''
}
export function WorkflowEditor() {
  const { t } = useTranslation()
  const { settings, tools } = useApp((s) => s.init!)
  const draft = useApp((s) => s.plan)
  const [empty] = useState<Plan>(() => ({
    version: 1,
    id: crypto.randomUUID(),
    steps: [],
    name: t('newFlow'),
    failure: 'continue',
  }))
  const plan = draft ?? empty
  const [examples, load] = useState<Plan[]>([])
  const [index, edit] = useState(0)
  const [drag, grab] = useState<number>()
  const [confirm, ask] = useState(false)
  const [next, choose] = useState('resize')
  const [status, tell] = useState('')
  const [valid, checked] = useState<{ plan: Plan; error: string }>()
  useEffect(() => {
    void api.examples().then(load, report)
  }, [])
  useEffect(() => {
    let live = true
    const handle = setTimeout(() => {
      void api.validate(plan).then(
        () => {
          if (live) checked({ plan, error: '' })
        },
        (p: unknown) => {
          if (live)
            checked({
              plan,
              error: typeof p === 'object' && p && 'code' in p ? String(p.code) : 'invalid',
            })
        },
      )
    }, 160)
    return () => {
      live = false
      clearTimeout(handle)
    }
  }, [plan])
  function change(part: Partial<Plan>) {
    tell('')
    set((s) => ({ plan: { ...(s.plan ?? empty), ...part } }))
  }
  function replace(p: Plan) {
    edit(0)
    set({ plan: structuredClone(p) })
    tell('')
  }
  function update(i: number, fn: (s: Step) => Step) {
    tell('')
    set((s) => {
      const plan = s.plan ?? empty
      return { plan: { ...plan, steps: plan.steps.map((v, j) => (i === j ? fn(v) : v)) } }
    })
  }
  function move(from: number, to: number) {
    change({ steps: moveStep(plan.steps, from, to) })
    edit(to)
  }
  const step = plan.steps[index]
  const saved = settings.workflows
  const ids: Record<string, string> = {
    web: 'flowWeb',
    share: 'flowShare',
    sound: 'flowSound',
    binder: 'flowBinder',
  }
  const issue = compatibility(plan, tools) || (valid?.plan === plan ? valid.error : 'loading')
  const stored = saved.find((s) => s.id === plan.id)
  const storable = !issue || (issue === 'EngineNotFound' && valid?.plan === plan && !valid.error)
  async function persist(p: Plan) {
    await api.validate(p)
    const workflows = [...saved.filter((w) => w.id !== p.id), structuredClone(p)]
    await save({ workflows })
    if (get().init?.settings.workflows === workflows) {
      replace(p)
      tell('exported')
    }
  }
  function duplicate() {
    return run(async () =>
      persist({ ...plan, id: crypto.randomUUID(), name: plan.name + ' · ' + t('copySuffix') }),
    )
  }
  const flowTools = tools.filter((s) => s.category !== 'files' || s.id === 'rename')
  const options = flowTools.filter((s) => s.available)
  return (
    <>
      <Runner
        plan={plan}
        invalid={issue ? t(issue) : undefined}
        extra={
          <>
            <button type="button" disabled={!storable} onClick={() => run(() => persist(plan))}>
              <Save />
              {t('saveFlow')}
            </button>
            <IconButton disabled={!storable} label={t('cloneFlow')} onClick={duplicate}>
              <Copy />
            </IconButton>
          </>
        }
      >
        <div className="row between">
          <h2>{t('workflow')}</h2>
          <div className="row">
            <IconButton
              label={t('newFlow')}
              onClick={() => replace({ ...empty, id: crypto.randomUUID() })}
            >
              <Plus />
            </IconButton>
            <IconButton
              label={t('importFlow')}
              onClick={() =>
                run(async () => {
                  const p = await api.importFlow()
                  if (p) replace(p)
                })
              }
            >
              <FileInput />
            </IconButton>
            <IconButton
              label={t('exportFlow')}
              disabled={!storable}
              onClick={() =>
                run(async () => {
                  if (await api.exportFlow(plan)) tell('exported')
                })
              }
            >
              <FileOutput />
            </IconButton>
            {stored && (
              <IconButton label={t('deleteFlow')} onClick={() => ask(true)}>
                <Trash2 />
              </IconButton>
            )}
          </div>
        </div>
        <select
          aria-label={t('chooseFlow')}
          value=""
          onChange={(e) => {
            const id = e.target.value
            const sample = examples.find((x) => x.id === id)
            if (sample)
              replace({ ...sample, id: crypto.randomUUID(), name: t(ids[id] ?? sample.name) })
            else {
              const p = saved.find((x) => x.id === id)
              if (p) replace(p)
            }
          }}
        >
          <option value="">{t('chooseFlow')}</option>
          <optgroup label={t('examples')}>
            {examples.map((p) => (
              <option key={p.id} value={p.id}>
                {t(ids[p.id] ?? p.name)}
              </option>
            ))}
          </optgroup>
          {!!saved.length && (
            <optgroup label={t('savedFlows')}>
              {saved.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </optgroup>
          )}
        </select>
        <label>
          {t('flowName')}
          <input
            maxLength={72}
            required
            value={plan.name}
            onChange={(e) => change({ name: e.target.value })}
          />
        </label>
        <label>
          {t('failure')}
          <select
            value={plan.failure}
            onChange={(e) => change({ failure: e.target.value as Plan['failure'] })}
          >
            <option value="continue">{t('continueBatch')}</option>
            <option value="stopBatch">{t('stopBatch')}</option>
          </select>
        </label>
        <small>{t('flowHint')}</small>
        <div className="flow-steps">
          {plan.steps.map((s, i) => (
            <div
              className={
                'flow-step ' + (index === i ? 'chosen ' : '') + (i === drag ? 'grabbed' : '')
              }
              key={i}
              data-step={i}
            >
              <span
                className="drag-handle"
                title={t('drag')}
                onPointerDown={(e) => {
                  e.currentTarget.setPointerCapture(e.pointerId)
                  grab(i)
                }}
                onPointerUp={(e) => {
                  const target = document
                    .elementFromPoint(e.clientX, e.clientY)
                    ?.closest<HTMLElement>('[data-step]')
                  if (drag !== undefined && target) move(drag, Number(target.dataset.step))
                  grab(undefined)
                }}
                onPointerCancel={() => grab(undefined)}
              >
                <GripVertical />
              </span>
              <input
                type="checkbox"
                aria-label={t('enabled') + ' ' + (i + 1)}
                checked={s.enabled}
                onChange={(e) => {
                  const enabled = e.target.checked
                  update(i, (x) => ({ ...x, enabled }))
                }}
              />
              <button
                type="button"
                className="link grow"
                aria-pressed={i === index}
                onClick={() => edit(i)}
              >
                {i + 1}. {t(s.action.tool)}
              </button>
              <IconButton
                label={t('up') + ' ' + (i + 1)}
                disabled={!i}
                onClick={() => move(i, i - 1)}
              >
                <ArrowUp />
              </IconButton>
              <IconButton
                label={t('down') + ' ' + (i + 1)}
                disabled={i === plan.steps.length - 1}
                onClick={() => move(i, i + 1)}
              >
                <ArrowDown />
              </IconButton>
              <IconButton
                label={t('remove') + ' ' + (i + 1)}
                onClick={() => {
                  change({ steps: plan.steps.filter((_, j) => j !== i) })
                  edit(0)
                }}
              >
                <X />
              </IconButton>
            </div>
          ))}
        </div>
        <div className="row">
          <select aria-label={t('addStep')} value={next} onChange={(e) => choose(e.target.value)}>
            {options.map((s) => (
              <option key={s.id} value={s.id}>
                {t(s.id)}
              </option>
            ))}
          </select>
          <button
            type="button"
            disabled={plan.steps.length >= 24}
            onClick={() => {
              const item = options.find((s) => s.id === next)
              if (item) {
                change({
                  steps: [...plan.steps, { enabled: true, action: structuredClone(item.defaults) }],
                })
                edit(plan.steps.length)
              }
            }}
          >
            <Plus />
            {t('addStep')}
          </button>
        </div>
        <div role="status" className={issue ? 'hint' : 'Completed'}>
          {issue ? t(issue) : t(status || 'valid')}
        </div>
        {plan.steps.filter((x) => x.enabled && x.action.tool.startsWith('video')).length > 1 && (
          <small>{t('reencoding')}</small>
        )}
        {step && (
          <>
            <h2>
              {t('step')} {index + 1} · {t(step.action.tool)}
            </h2>
            <Fields
              key={index + step.action.tool}
              action={step.action}
              advanced
              update={(fn) => update(index, (s) => ({ ...s, action: fn(s.action) }))}
            />
          </>
        )}
      </Runner>
      {confirm && (
        <Modal title={t('deleteFlow')} onClose={() => ask(false)}>
          <p>{t('deleteFlowHint')}</p>
          <button
            onClick={() =>
              run(async () => {
                await save({ workflows: saved.filter((w) => w.id !== plan.id) })
                ask(false)
              })
            }
          >
            {t('deleteFlow')}
          </button>
        </Modal>
      )}
    </>
  )
}
