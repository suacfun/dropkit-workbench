import { useState, useEffect, useRef } from 'react'
import { useVirtualizer } from '@tanstack/react-virtual'
import {
  Activity,
  History,
  Square,
  FolderOpen,
  RotateCcw,
  Search,
  Info,
  CheckCircle2,
  AlertCircle,
  LoaderCircle,
  Ban,
} from 'lucide-react'
import { useTranslation } from 'react-i18next'
import { IconButton, Modal, Issue } from './components'
import { displayName, refresh, run, useApp, set } from './store'
import { api } from './services'
import { duration, date, bytes } from './i18n'
import type { Task } from './types'
function cancel(id: string, batch = false) {
  return run(async () => {
    await api.cancel(id, batch)
    await refresh()
  })
}
function retry(id: string) {
  return run(async () => {
    await api.retry(id)
    await refresh()
  })
}
function Actions({ task }: { task: Task }) {
  const { t } = useTranslation()
  return (
    <>
      {!task.finishedAt && (
        <IconButton
          disabled={task.status === 'Cancelling'}
          label={t('cancel')}
          onClick={() => cancel(task.id)}
        >
          <Square />
        </IconButton>
      )}
      {['Cancelled', 'Failed', 'Interrupted'].includes(task.status) && (
        <IconButton label={t('retry')} onClick={() => retry(task.id)}>
          <RotateCcw />
        </IconButton>
      )}
      {!!task.outcome.outputFiles.length && (
        <IconButton label={t('reveal')} onClick={() => run(() => api.reveal(task.id))}>
          <FolderOpen />
        </IconButton>
      )}
    </>
  )
}
function TaskDetails({ task: x, close }: { task: Task; close: () => void }) {
  const { t } = useTranslation()
  return (
    <Modal title={t('result')} onClose={close}>
      <div className="stack">
        <div className="row">
          <strong>
            {t(x.toolId)} · {t(x.status)}
          </strong>
          <small>{date(x.createdAt)}</small>
          <Actions task={x} />
        </div>
        <code>{x.batchId}</code>
        {!!x.error && <Issue problem={x.error} />}
        {x.outcome.warnings.map((w, i) => (
          <p className="warning" key={i}>
            {t(w)}
          </p>
        ))}
        <strong>
          {t('input')} · {bytes(x.inputBytes)}
        </strong>
        <code>{x.request.files.join('\n')}</code>
        {!!x.outcome.outputFiles.length && (
          <>
            <strong>
              {t('output')} · {bytes(x.outcome.outputBytes)}
              {x.inputBytes > 0
                ? ' (' + ((x.outcome.outputBytes / x.inputBytes - 1) * 100).toFixed(1) + '%)'
                : ''}
            </strong>
            <code>{x.outcome.outputFiles.join('\n')}</code>
          </>
        )}
        <ol>
          {x.request.plan.steps
            .filter((s) => s.enabled)
            .map((s, i) => (
              <li key={i}>
                {t(s.action.tool)}{' '}
                {i < x.step || x.status === 'Completed' ? '✓' : i === x.step ? t(x.status) : ''}
              </li>
            ))}
        </ol>
        {x.outcome.data && <pre>{JSON.stringify(x.outcome.data, null, 2)}</pre>}
      </div>
    </Modal>
  )
}
function Progress({ x }: { x: Task }) {
  const { t } = useTranslation()
  if (x.finishedAt)
    return (
      <small title={x.outcome.outputFiles[0]}>
        {x.error
          ? t(x.error.code)
          : x.outcome.warnings.includes('skipped')
            ? t('skipped')
            : x.outcome.outputFiles[0]
              ? displayName(x.outcome.outputFiles[0])
              : '—'}
      </small>
    )
  const steps = x.request.plan.steps.filter((s) => s.enabled)
  return (
    <div className="grow">
      <small>
        {steps.length > 1 ? x.step + 1 + '/' + steps.length + ' ' : ''}
        {t(x.stage)} {x.progress !== null ? Math.floor(x.progress * 100) + '%' : ''}
      </small>
      {x.status !== 'Pending' && (
        <progress aria-label={t('progress')} max="1" value={x.progress ?? undefined} />
      )}
    </div>
  )
}
export function TaskList({
  tasks,
  compact = false,
  queue = false,
}: {
  tasks: Task[]
  compact?: boolean
  queue?: boolean
}) {
  const { t } = useTranslation()
  const [detail, show] = useState<Task>()
  const [clock, tick] = useState(Date.now())
  const [selected, select] = useState<string[]>([])
  const ref = useRef<HTMLDivElement>(null)
  const v = useVirtualizer({
    count: tasks.length,
    getScrollElement: () => ref.current,
    estimateSize: () => 48,
    overscan: 8,
  })
  useEffect(() => {
    if (!queue) return
    const h = setInterval(() => tick(Date.now()), 1000)
    return () => clearInterval(h)
  }, [queue])
  const chosen = tasks.filter((x) => selected.includes(x.id) && !x.finishedAt)
  if (!tasks.length)
    return (
      <div className="empty panel">
        {queue ? <Activity /> : <History />}
        <p>{t(queue ? 'noActive' : 'noRecent')}</p>
      </div>
    )
  return (
    <div className="task-table panel">
      {!!chosen.length && (
        <button
          className="link"
          onClick={() =>
            run(async () => {
              for (const x of chosen) await api.cancel(x.id)
              select([])
              await refresh()
            })
          }
        >
          {t('cancelSelected')} ({chosen.length})
        </button>
      )}
      <div className="task-row table-head">
        <span>{t('fileName')}</span>
        <span>{t('tool')}</span>
        <span>{t('status')}</span>
        <span>{t(queue ? 'progress' : 'outputPath')}</span>
        <span>{t('time')}</span>
        <span>{t('actions')}</span>
      </div>
      <div
        ref={ref}
        style={{ height: Math.min(tasks.length * 48, compact ? 240 : 520) }}
        className="list"
      >
        <div style={{ height: v.getTotalSize(), position: 'relative' }}>
          {v.getVirtualItems().map((item) => {
            const x = tasks[item.index]!
            const f = x.request.files[0]
            const Icon =
              x.status === 'Completed'
                ? CheckCircle2
                : x.status === 'Cancelled'
                  ? Ban
                  : x.finishedAt
                    ? AlertCircle
                    : LoaderCircle
            return (
              <div
                key={x.id}
                className="task-row data"
                style={{ transform: 'translateY(' + item.start + 'px)' }}
              >
                <div className="row">
                  {queue && !x.finishedAt && (
                    <input
                      aria-label={displayName(f)}
                      type="checkbox"
                      checked={selected.includes(x.id)}
                      onChange={(e) =>
                        select(
                          e.target.checked
                            ? [...selected, x.id]
                            : selected.filter((id) => id !== x.id),
                        )
                      }
                    />
                  )}
                  <button className="link file-name" onClick={() => show(x)} title={f}>
                    {displayName(f)}
                    {x.request.files.length > 1 ? ' +' + (x.request.files.length - 1) : ''}
                  </button>
                </div>
                <span title={x.request.plan.name}>{t(x.toolId)}</span>
                <span className={'row ' + x.status}>
                  <Icon />
                  {x.outcome.warnings.includes('skipped') ? t('skipped') : t(x.status)}
                </span>
                <Progress x={x} />
                <small>
                  {x.startedAt ? duration(Math.max(0, (x.finishedAt ?? clock) - x.startedAt)) : '—'}
                </small>
                <div className="row">
                  <Actions task={x} />
                  <IconButton label={t('details')} onClick={() => show(x)}>
                    <Info />
                  </IconButton>
                </div>
              </div>
            )
          })}
        </div>
      </div>
      {detail && (
        <TaskDetails
          task={tasks.find((x) => x.id === detail.id) ?? detail}
          close={() => show(undefined)}
        />
      )}
    </div>
  )
}
export function Tasks({ queue }: { queue: boolean }) {
  const { t } = useTranslation()
  const active = useApp((s) => s.active)
  const past = useApp((s) => s.history)
  const [q, query] = useState('')
  const [status, filter] = useState('')
  const [tool, byTool] = useState('')
  const tasks = queue ? [...active, ...past.slice(0, 30)] : past
  const filtered = tasks.filter(
    (x) =>
      (!status || x.status === status) &&
      (!tool || x.toolId === tool) &&
      [x.batchId, t(x.toolId), ...x.request.files, ...x.outcome.outputFiles]
        .join(' ')
        .toLocaleLowerCase()
        .includes(q.toLocaleLowerCase()),
  )
  return (
    <div className="scroll">
      <div className="row filters">
        <label className="search grow">
          <Search />
          <input
            type="search"
            placeholder={t('search')}
            aria-label={t('search')}
            value={q}
            onChange={(e) => query(e.target.value)}
          />
        </label>
        <select aria-label={t('status')} value={status} onChange={(e) => filter(e.target.value)}>
          <option value="">{t('status')}</option>
          {[
            'Pending',
            'Running',
            'Preparing',
            'Completed',
            'Failed',
            'Cancelled',
            'Cancelling',
            'Interrupted',
          ].map((s) => (
            <option key={s} value={s}>
              {t(s)}
            </option>
          ))}
        </select>
        <select aria-label={t('tool')} value={tool} onChange={(e) => byTool(e.target.value)}>
          <option value="">{t('tool')}</option>
          {[...new Set(tasks.map((x) => x.toolId))].map((s) => (
            <option key={s} value={s}>
              {t(s)}
            </option>
          ))}
        </select>
      </div>
      {queue &&
        [...new Set(active.map((x) => x.batchId))].map((id) => (
          <div className="row between" key={id}>
            <code>
              {id.slice(0, 8)} · {active.filter((x) => x.batchId === id).length}
            </code>
            <button className="link" onClick={() => cancel(id, true)}>
              {t('cancelBatch')}
            </button>
          </div>
        ))}
      {!filtered.length && tasks.length ? (
        <p>{t('noMatch')}</p>
      ) : (
        <TaskList tasks={filtered} queue={queue} />
      )}
      {!queue && past.length >= 100 && (
        <button
          onClick={() =>
            run(async () => {
              const next = await api.history(past.length)
              set({ history: [...past, ...next] })
            })
          }
        >
          {t('more')}
        </button>
      )}
    </div>
  )
}
