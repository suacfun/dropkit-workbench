import { useState, useRef, useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { useVirtualizer } from '@tanstack/react-virtual'
import {
  FilePlus2,
  FolderPlus,
  ClipboardPaste,
  ArrowUpFromLine,
  File,
  Image,
  Film,
  FileAudio,
  FileText,
  X,
  Star,
  Info,
  ArrowRight,
  Crop,
  Minimize2,
  RefreshCw,
  ShieldMinus,
  ChevronUp,
  ChevronDown,
} from 'lucide-react'
import type { FileInfo, Spec, Page } from './types'
import { IconButton, Modal, Issue } from './components'
import { choose, useApp, set, pick, save, navigate, pasteFiles, loadThumb } from './store'
import { bytes, date } from './i18n'
import { TaskList } from './tasks'
import { Metadata } from './metadata'

const toolIcons: Record<string, typeof Image> = {
  convert: RefreshCw,
  compress: Minimize2,
  resize: Crop,
  stripImage: ShieldMinus,
  image: Image,
  video: Film,
  audio: FileAudio,
  pdf: FileText,
  files: File,
}
export function Browser({ small = false }: { small?: boolean }) {
  const { t } = useTranslation()
  return (
    <div className="row">
      <button type="button" className={small ? '' : 'primary'} onClick={() => pick()}>
        <FilePlus2 />
        {t(small ? 'add' : 'browse')}
      </button>
      <IconButton label={t('folder')} onClick={() => pick(true)}>
        <FolderPlus />
      </IconButton>
      <IconButton label={t('pasteFiles')} onClick={pasteFiles}>
        <ClipboardPaste />
      </IconButton>
    </div>
  )
}
function FileThumb({ file }: { file: FileInfo }) {
  const src = useApp((s) => s.thumbs[file.path])
  useEffect(() => {
    if (file.kind === 'image' && file.readable && !file.problem) loadThumb(file.path)
  }, [file.path, file.kind, file.readable, file.problem])
  if (file.kind === 'image' && src) return <img className="file-thumb" alt="" src={src} />
  const Icon = toolIcons[file.kind] ?? File
  return <Icon className={'tint ' + file.kind} />
}
export function Inputs({ reorder = false }: { reorder?: boolean }) {
  const files = useApp((s) => s.files)
  const { t } = useTranslation()
  const [detail, show] = useState<FileInfo>()
  const ref = useRef<HTMLDivElement>(null)
  const v = useVirtualizer({
    count: files.length,
    getScrollElement: () => ref.current,
    estimateSize: () => 50,
    overscan: 6,
  })
  function move(i: number, dir: number) {
    const a = [...files]
    const x = a.splice(i, 1)[0]
    if (x) {
      a.splice(i + dir, 0, x)
      set({ files: a })
    }
  }
  return (
    <section className="inputs panel">
      <div className="row between header">
        <h2>
          {t('selected')} <span className="badge">{files.length}</span>
        </h2>
        <div className="row">
          {!!files.length && (
            <button type="button" className="link" onClick={() => set({ files: [] })}>
              {t('clear')}
            </button>
          )}
          <Browser small />
        </div>
      </div>
      {!files.length && <p className="center">{t('empty')}</p>}
      <div className="list" ref={ref} style={{ height: Math.min(files.length, 4) * 50 }}>
        <div style={{ height: v.getTotalSize(), position: 'relative' }}>
          {v.getVirtualItems().map((r) => {
            const f = files[r.index]!
            const p = f.properties
            return (
              <div
                className="file-row"
                style={{ transform: 'translateY(' + r.start + 'px)' }}
                key={r.key}
              >
                <FileThumb file={f} />
                <div className="grow">
                  <strong title={f.path}>{f.name}</strong>
                  <small>
                    {f.problem ? (
                      <span className="danger">{t(f.problem.code)}</span>
                    ) : (
                      <>
                        {f.mime} {p?.width && p?.height ? ' · ' + p.width + ' × ' + p.height : ''}{' '}
                        {p?.duration
                          ? ' · ' +
                            new Intl.NumberFormat(document.documentElement.lang || undefined, {
                              maximumFractionDigits: 2,
                            }).format(Number(p.duration)) +
                            ' s'
                          : ''}{' '}
                        {p?.pages ? ' · ' + p.pages + ' ' + t('pages') : ''}
                      </>
                    )}
                  </small>
                </div>
                <span className="size">{bytes(f.size)}</span>
                {reorder && (
                  <>
                    <IconButton
                      label={t('up')}
                      disabled={r.index === 0}
                      onClick={() => move(r.index, -1)}
                    >
                      <ChevronUp />
                    </IconButton>
                    <IconButton
                      label={t('down')}
                      disabled={r.index === files.length - 1}
                      onClick={() => move(r.index, 1)}
                    >
                      <ChevronDown />
                    </IconButton>
                  </>
                )}
                <IconButton label={t('info')} onClick={() => show(f)}>
                  <Info />
                </IconButton>
                <IconButton
                  label={t('remove') + ' ' + f.name}
                  onClick={() => set({ files: files.filter((x) => x.path !== f.path) })}
                >
                  <X />
                </IconButton>
              </div>
            )
          })}
        </div>
      </div>
      {detail && (
        <Modal title={t('info')} onClose={() => show(undefined)}>
          <code>{detail.path}</code>
          <p>
            {detail.mime} · {bytes(detail.size)} · {detail.modified && date(detail.modified)}
          </p>
          {detail.problem && <Issue problem={detail.problem} />}
          <Metadata value={detail.properties} />
        </Modal>
      )}
    </section>
  )
}
export function ToolList({ tools }: { tools: Spec[] }) {
  const { t } = useTranslation()
  const favorites = useApp((s) => s.init!.settings.favorites)
  return (
    <div className="tools">
      {tools.map((tool) => {
        const Icon = toolIcons[tool.id] ?? toolIcons[tool.category] ?? File
        const favorite = favorites.includes(tool.id)
        return (
          <div className="tool" key={tool.id}>
            <button className="tool-main" disabled={!tool.available} onClick={() => choose(tool)}>
              <span className={'tint ' + tool.category}>
                <Icon />
              </span>
              <span className="grow">
                <strong>{t(tool.id)}</strong>
                <small>{tool.available ? t(tool.id + '.desc') : t('EngineNotFound')}</small>
              </span>
            </button>
            <IconButton
              label={t(favorite ? 'unfavorite' : 'favorite')}
              className={'icon star ' + (favorite ? 'on' : '')}
              onClick={() =>
                save({
                  favorites: favorite
                    ? favorites.filter((x) => x !== tool.id)
                    : [...favorites, tool.id],
                })
              }
            >
              <Star fill={favorite ? 'currentColor' : 'none'} />
            </IconButton>
          </div>
        )
      })}
    </div>
  )
}
export function Workspace({ page }: { page: Page }) {
  const { t } = useTranslation()
  const { tools, settings } = useApp((s) => s.init!)
  const files = useApp((s) => s.files)
  const history = useApp((s) => s.history)
  const hover = useApp((s) => s.hover)
  const home = page === 'home'
  const usage = useApp((s) => s.usage)
  const count = (id: string) => usage[id] ?? 0
  const preferred = ['convert', 'compress', 'pdfMerge', 'rename', 'videoConvert', 'extract']
  const rank = (id: string) => {
    const pos = preferred.indexOf(id)
    return pos < 0 ? preferred.length : pos
  }
  const list = home
    ? files.length
      ? tools.filter((s) => files.every((f) => f.recommended.includes(s.id)))
      : [...tools]
          .filter((s) => s.available)
          .sort(
            (a, b) =>
              Number(settings.favorites.includes(b.id)) -
                Number(settings.favorites.includes(a.id)) ||
              count(b.id) - count(a.id) ||
              rank(a.id) - rank(b.id),
          )
          .slice(0, Math.max(settings.favorites.length, 4))
    : tools.filter((t) => t.category === page)
  return (
    <div className="scroll">
      {files.length ? (
        <Inputs />
      ) : (
        <div className={'drop ' + (hover ? 'over' : '')}>
          <div className="tray">
            <ArrowUpFromLine />
          </div>
          <div className="grow">
            <h2>{t(hover ? 'dropping' : 'drop')}</h2>
            <p>{t('dropHint')}</p>
          </div>
          <Browser />
        </div>
      )}
      <div className="section-head">
        <h2>{t(home ? (files.length ? 'recommended' : 'common') : 'tools')}</h2>
      </div>
      {(list.some((s) => !s.available && s.engine === 'ffmpeg') ||
        files.some((f) => f.problem?.code === 'EngineNotFound')) && (
        <button className="link" onClick={() => navigate('settings')}>
          {t('engineHint')} →
        </button>
      )}
      {list.length ? <ToolList tools={list} /> : <p>{t('noTools')}</p>}
      {home && (
        <>
          <div className="section-head">
            <h2>{t('recent')}</h2>
            <button className="link" onClick={() => navigate('history')}>
              {t('viewAll')}
              <ArrowRight />
            </button>
          </div>
          <TaskList tasks={history.slice(0, 5)} compact />
        </>
      )}
    </div>
  )
}
