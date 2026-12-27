import { useState } from 'react'
import { Engines } from './media'
import { useTranslation } from 'react-i18next'
import { useApp, save, run, refresh } from './store'
import { Select, Toggle, Destination } from './components'
import { api } from './services'

export function Preferences() {
  const [saved, mark] = useState(false)
  const [cleared, cacheCount] = useState<number | null>(null)
  const { t } = useTranslation()
  const s = useApp((x) => x.init!.settings)
  return (
    <div className="scroll preferences">
      <section className="panel stack">
        <h2>{t('general')}</h2>
        <div className="pair">
          <Select
            label={t('language')}
            value={s.language}
            options={['system', 'zh-CN', 'en-US']}
            onChange={(language) => save({ language })}
          />
          <Select
            label={t('theme')}
            value={s.theme}
            options={['system', 'light', 'dark']}
            onChange={(theme) => save({ theme })}
          />
        </div>
        <div className="pair">
          <Select
            label={t('startupPage')}
            value={s.startupPage}
            options={['home', 'workflow', 'queue', 'history', 'settings', 'help']}
            onChange={(startupPage) => save({ startupPage })}
          />
          <Toggle
            text={t('startMaximized')}
            checked={s.startMaximized}
            onChange={(startMaximized) => save({ startMaximized })}
          />
        </div>
        <div className="pair">
          <Select
            label={t('scale')}
            value={s.scale + '%'}
            options={['85%', '100%', '110%', '125%', '150%']}
            raw
            onChange={(x) => save({ scale: parseInt(x) })}
          />
          <Select
            label={t('concurrency')}
            value={String(s.concurrency)}
            raw
            options={Array.from({ length: 8 }, (_, i) => String(i + 1))}
            onChange={(x) => save({ concurrency: Number(x) })}
          />
        </div>
        <Toggle text={t('compact')} checked={s.compact} onChange={(compact) => save({ compact })} />
        <Toggle
          text={t('notifications')}
          checked={s.notifications}
          onChange={(notifications) => save({ notifications })}
        />
      </section>
      <section className="panel stack">
        <h2>{t('output')}</h2>
        <Destination
          directory={s.directory}
          policy={s.policy}
          change={(directory, policy) => save({ directory, policy })}
        />
        <label>
          {t('quality')} · {s.quality}
          <input
            type="range"
            min="1"
            max="100"
            value={s.quality}
            onChange={(e) => save({ quality: e.target.valueAsNumber })}
          />
        </label>
      </section>
      <Engines />
      <section className="panel stack">
        <h2>{t('privacy')}</h2>
        <p>{t('privacyDesc')}</p>
        <button
          onClick={() =>
            run(async () => {
              if (await api.clear()) await refresh()
            })
          }
        >
          {t('clearHistory')}
        </button>
        <button
          onClick={() =>
            run(async () => {
              cacheCount(await api.clearCache())
            })
          }
        >
          {t('clearCache')}
        </button>
        {cleared !== null && cleared > 0 && (
          <span role="status">{t('cacheCleared', { count: cleared })}</span>
        )}
        <p>{t('diagnosticsHint')}</p>
        <div className="row">
          <button
            onClick={() =>
              run(async () => {
                mark(false)
                mark(await api.diagnostics())
              })
            }
          >
            {t('diagnostics')}
          </button>
          {saved && <span role="status">{t('exported')}</span>}
        </div>
      </section>
    </div>
  )
}
export function Help() {
  const { t } = useTranslation()
  const v = useApp((s) => s.init!.version)
  return (
    <div className="scroll preferences">
      <section className="panel stack">
        <h2>DropKit · {v}</h2>
        <p>{t('guide')}</p>
        <p>{t('localHint')}</p>
        <p>{t('feedback')}</p>
        <p>{t('license')}</p>
      </section>
    </div>
  )
}
