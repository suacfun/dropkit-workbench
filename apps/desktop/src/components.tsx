import { useTranslation } from 'react-i18next'
import * as Dialog from '@radix-ui/react-dialog'
import { X, FolderOpen, RotateCcw, AlertTriangle } from 'lucide-react'
import type { ReactNode, ButtonHTMLAttributes } from 'react'
import type { Problem, Policy } from './types'
import { run } from './store'
import { api } from './services'

export function IconButton({
  label,
  children,
  ...props
}: { label: string; children: ReactNode } & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button type="button" className="icon" title={label} aria-label={label} {...props}>
      {children}
    </button>
  )
}
export function Modal({
  title,
  onClose,
  children,
}: {
  title: string
  onClose: () => void
  children: ReactNode
}) {
  const { t } = useTranslation()
  return (
    <Dialog.Root
      open
      onOpenChange={(x) => {
        if (!x) onClose()
      }}
    >
      <Dialog.Portal>
        <Dialog.Overlay className="overlay" />
        <Dialog.Content className="modal" aria-describedby={undefined}>
          <div className="row between">
            <Dialog.Title>{title}</Dialog.Title>
            <Dialog.Close aria-label={t('close')} title={t('close')} className="icon">
              <X />
            </Dialog.Close>
          </div>
          {children}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  )
}
export function Issue({ problem }: { problem: Problem }) {
  const { t } = useTranslation()
  return (
    <div role="alert" className="issue">
      <div className="row">
        <AlertTriangle />
        {t(problem.code)}
      </div>
      <details>
        <summary>{t('details')}</summary>
        <code>
          {problem.code} · {problem.detail}
        </code>
      </details>
    </div>
  )
}
export function Select<T extends string>({
  label,
  value,
  options,
  onChange,
  raw = false,
}: {
  label: string
  value: T
  options: readonly T[]
  onChange: (v: T) => void
  raw?: boolean
}) {
  const { t } = useTranslation()
  return (
    <label>
      {label}
      <select
        value={options.includes(value) ? value : ''}
        aria-invalid={!options.includes(value) || undefined}
        onChange={(e) => onChange(e.target.value as T)}
      >
        {!options.includes(value) && (
          <option value="" disabled>
            {t('chooseSupported')}
          </option>
        )}
        {options.map((o) => (
          <option key={o} value={o}>
            {raw ? o : t(o, { defaultValue: o })}
          </option>
        ))}
      </select>
    </label>
  )
}
export function Toggle({
  text,
  checked,
  onChange,
}: {
  text: string
  checked: boolean
  onChange: (b: boolean) => void
}) {
  return (
    <label className="row toggle">
      <input
        type="checkbox"
        checked={checked}
        onChange={(e) => onChange(e.currentTarget.checked)}
      />
      {text}
    </label>
  )
}
export function Destination({
  directory,
  policy,
  change,
  allowOverwrite = true,
}: {
  directory: string | null
  policy: Policy
  allowOverwrite?: boolean
  change: (d: string | null, p: Policy) => void
}) {
  const { t } = useTranslation()
  return (
    <>
      <div>
        <div className="label">{t('destination')}</div>
        <div className="row path">
          <code title={directory ?? t('nextTo')}>{directory ?? t('nextTo')}</code>
          <IconButton
            label={t('choose')}
            onClick={() =>
              run(async () => {
                const d = await api.output()
                if (d) change(d, policy)
              })
            }
          >
            <FolderOpen />
          </IconButton>
          {directory && (
            <IconButton label={t('reset')} onClick={() => change(null, policy)}>
              <RotateCcw />
            </IconButton>
          )}
        </div>
      </div>
      <Select
        label={t('conflict')}
        value={policy}
        options={
          allowOverwrite ? ['number', 'skip', 'ask', 'overwrite'] : ['number', 'skip', 'ask']
        }
        onChange={(p) => change(directory, p)}
      />
    </>
  )
}
