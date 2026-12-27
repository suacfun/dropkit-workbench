import { createRoot } from 'react-dom/client'
import { StrictMode, useState, useEffect } from 'react'
import { listen } from '@tauri-apps/api/event'
import { useTranslation } from 'react-i18next'
import {
  LayoutGrid,
  Image,
  Film,
  AudioLines,
  Files,
  FileText,
  Workflow,
  ListChecks,
  History,
  Settings,
  PanelLeft,
  ShieldCheck,
  CircleHelp,
  LoaderCircle,
} from 'lucide-react'
import i18n, { language } from './i18n'
import { api } from './services'
import { useApp, addFiles, pasteFiles, navigate, refresh, run, set, get, report } from './store'
import type { Page, Problem, Status } from './types'
import { WorkflowEditor } from './workflow'
import { Workspace } from './workspace'
import { Editor, Back } from './editor'
import { Tasks } from './tasks'
import { Preferences, Help } from './settings'
import { Modal, Issue, Toggle, IconButton } from './components'
import './style.css'

const icons: Record<Page, typeof Image> = {
  home: LayoutGrid,
  image: Image,
  video: Film,
  audio: AudioLines,
  pdf: FileText,
  files: Files,
  workflow: Workflow,
  queue: ListChecks,
  history: History,
  settings: Settings,
  help: CircleHelp,
}
function App() {
  const { t } = useTranslation()
  const { page, init, active, hover, folders, action, error, inspecting, storageError } = useApp()
  const [collapsed, fold] = useState(false)
  const [recursive, include] = useState(false)
  const [exit, ask] = useState(false)
  useEffect(() => {
    const paste = (e: KeyboardEvent) => {
      if (
        !e.isTrusted ||
        e.defaultPrevented ||
        e.repeat ||
        !e.ctrlKey ||
        e.shiftKey ||
        e.altKey ||
        e.key.toLowerCase() !== 'v'
      )
        return
      if (
        !get().init ||
        document.querySelector('[role=dialog]') ||
        (e.target instanceof Element &&
          e.target.closest('input, textarea, select,[contenteditable]'))
      )
        return
      e.preventDefault()
      void pasteFiles()
    }
    window.addEventListener('keydown', paste)
    let live = true
    let timer: ReturnType<typeof setTimeout> | undefined
    let completed = false
    const events = [
      listen<boolean>('hover', (e) => set({ hover: e.payload })),
      listen<{ Ok?: string[]; Err?: Problem }>('selection', (e) => {
        set({ hover: false })
        if (e.payload.Ok) void run(() => addFiles(e.payload.Ok!))
        else report(e.payload.Err)
      }),
      listen<Status | null>('queue', (e) => {
        completed = completed || !!e.payload
        if (!timer)
          timer = setTimeout(() => {
            const history = completed
            completed = false
            timer = undefined
            void run(() => refresh(history))
          }, 140)
      }),
      listen('confirm-exit', () => ask(true)),
    ]
    void run(async () => {
      await Promise.all(events)
      if (!live) return
      const init = await api.init()
      if (live) {
        const starts: Page[] = ['home', 'workflow', 'queue', 'history', 'settings', 'help']
        const page = starts.includes(init.settings.startupPage as Page)
          ? (init.settings.startupPage as Page)
          : 'home'
        set({ init, page })
        await refresh()
      }
    })
    const sync = setInterval(() => {
      if (get().active.length) void run(() => refresh())
    }, 2500)
    return () => {
      live = false
      window.removeEventListener('keydown', paste)
      clearInterval(sync)
      clearTimeout(timer)
      for (const ev of events) void ev.then((stop) => stop()).catch(report)
    }
  }, [])
  const prefs = init?.settings
  useEffect(() => {
    if (!prefs) return
    const lang = language(prefs.language)
    void i18n.changeLanguage(lang)
    document.documentElement.lang = lang
    document.documentElement.dataset.theme = prefs.theme
    document.documentElement.style.fontSize = (13 * prefs.scale) / 100 + 'px'
  }, [prefs])
  if (!init) return <div className="scroll">{error ? <Issue problem={error} /> : t('loading')}</div>
  const spec = init.tools.find((x) => x.id === action?.tool)
  const first = folders[0]
  function nav(id: Page) {
    const Icon = icons[id]
    return (
      <button
        key={id}
        onClick={() => navigate(id)}
        aria-label={t(id)}
        title={t(id)}
        aria-current={page === id ? 'page' : undefined}
      >
        <Icon />
        <span>{t(id)}</span>
        {id === 'queue' && !!active.length && <b className="badge">{active.length}</b>}
      </button>
    )
  }
  const waiting = active.filter((x) => x.status === 'Pending').length
  return (
    <div
      className={
        'shell ' +
        (collapsed ? 'collapsed ' : '') +
        (prefs?.compact ? 'compact ' : '') +
        (hover ? 'hover' : '')
      }
    >
      <aside>
        <div className="brand">
          <svg role="img" aria-label="DropKit" viewBox="0 0 32 32">
            <rect width="32" height="32" rx="7" fill="#356acc" />
            <path fill="#b4d4ff" d="M5 8h7l3 3h12v13H5z" />
            <rect x="4" y="13" width="24" height="12" rx="2" fill="white" />
            <path fill="#356acc" d="M14 7h4v10h3l-5 5-5-5h3z" />
          </svg>
          <strong>DropKit</strong>
        </div>
        <nav aria-label={t('primaryNav')}>
          {nav('home')}
          <h3>{t('tools')}</h3>
          {[...new Set(init.tools.map((x) => x.category))].map(nav)}
          <h3>{t('activity')}</h3>
          {nav('workflow')}
          {nav('queue')}
          {nav('history')}
        </nav>
        <nav className="bottom" aria-label={t('supportNav')}>
          {nav('settings')}
          {nav('help')}
        </nav>
      </aside>
      <main>
        <header>
          <IconButton label={t(collapsed ? 'expand' : 'collapse')} onClick={() => fold(!collapsed)}>
            <PanelLeft />
          </IconButton>
          <span className="divider" />
          {action && <Back />}
          <h1>{t(action?.tool ?? page)}</h1>
          <div className="grow" />
          {!!inspecting && (
            <small className="row">
              <LoaderCircle />
              {t('inspect')}
            </small>
          )}
        </header>
        {storageError && (
          <section className="warning row">
            <div className="grow">
              <strong>
                {t('storageProblem')} · {t(storageError.code)}
              </strong>
              <p>{t('storageAdvice')}</p>
            </div>
            <button
              type="button"
              className="primary"
              onClick={() =>
                run(async () => {
                  await api.retryStorage()
                  await refresh()
                })
              }
            >
              {t('retrySave')}
            </button>
          </section>
        )}
        {action && spec ? (
          <Editor key={spec.id} action={action} spec={spec} />
        ) : page === 'workflow' ? (
          <WorkflowEditor />
        ) : page === 'settings' ? (
          <Preferences />
        ) : page === 'help' ? (
          <Help />
        ) : page === 'queue' || page === 'history' ? (
          <Tasks key={page} queue={page === 'queue'} />
        ) : (
          <Workspace page={page} />
        )}
      </main>
      <footer>
        <span className="row">
          <ShieldCheck />
          {t('local')}
        </span>
        <span className="divider" />
        <span>{t('running', { count: active.length - waiting })}</span>
        <span>{t('waiting', { count: waiting })}</span>
        <span className="grow" />
        <span className="engine-status">{t(init.media ? 'mediaReady' : 'mediaMissing')}</span>
        <span className="divider" />
        <span>v{init.version}</span>
      </footer>
      {hover && <div className="drop-mask">{t('dropping')}</div>}
      {first && (
        <Modal title={t('scan')} onClose={() => set({ folders: folders.slice(1) })}>
          <div className="stack">
            <code>{first}</code>
            <p>{t('scanHint')}</p>
            <Toggle text={t('recursive')} checked={recursive} onChange={include} />
            <button
              className="primary"
              onClick={() =>
                run(async () => {
                  set({ folders: folders.slice(1) })
                  await addFiles(await api.scan(first, recursive))
                })
              }
            >
              {t('continue')}
            </button>
          </div>
        </Modal>
      )}
      {error && (
        <Modal title={t('error')} onClose={() => set({ error: undefined })}>
          <Issue problem={error} />
        </Modal>
      )}
      {exit && !storageError && (
        <Modal title={t('confirmExit')} onClose={() => ask(false)}>
          <p>{t('exitHint')}</p>
          <div className="row">
            <button onClick={() => ask(false)}>{t('cancel')}</button>
            <button onClick={() => run(api.quit)}>{t('exit')}</button>
          </div>
        </Modal>
      )}
    </div>
  )
}
createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
