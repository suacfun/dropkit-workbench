import i18n from 'i18next'
import { initReactI18next } from 'react-i18next'
import { messages } from './messages'
export function language(setting: string) {
  return setting === 'system'
    ? navigator.language.toLowerCase().startsWith('zh')
      ? 'zh-CN'
      : 'en-US'
    : setting
}
function dictionary(i: number) {
  return Object.fromEntries(Object.entries(messages).map(([k, v]) => [k, v[i]]))
}
void i18n.use(initReactI18next).init({
  lng: language('system'),
  fallbackLng: 'en-US',
  keySeparator: false,
  interpolation: { escapeValue: false },
  resources: {
    'en-US': { translation: dictionary(0) },
    'zh-CN': { translation: dictionary(1) },
  },
})
export function bytes(n: number) {
  const idx = Math.max(0, Math.min(4, Math.floor(Math.log2(Math.max(n, 1)) / 10)))
  return (
    new Intl.NumberFormat(i18n.language, { maximumFractionDigits: idx ? 1 : 0 }).format(
      n / 1024 ** idx,
    ) +
    ' ' +
    ['B', 'KiB', 'MiB', 'GiB', 'TiB'][idx]
  )
}
export function date(ms: number) {
  return new Intl.DateTimeFormat(i18n.language, { dateStyle: 'short', timeStyle: 'short' }).format(
    ms,
  )
}
export function duration(ms: number) {
  const s = Math.floor(ms / 1000)
  return [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60]
    .map((x) => String(x).padStart(2, '0'))
    .join(':')
}
export default i18n
