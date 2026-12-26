import { expect, it } from 'vitest'
import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { Select, IconButton } from './components'
import { duration, language, bytes } from './i18n'
import { messages } from './messages'
import { displayName, mergeFiles } from './store'
import type { FileInfo } from './types'
it('formats the real value and handles paths', () => {
  expect(bytes(1024)).toContain('KiB')
  expect(duration(3602000)).toEqual('01:00:02')
  expect(displayName('D:\\sample\\中文 A.pdf')).toBe('中文 A.pdf')
  expect(language('zh-CN')).toBe('zh-CN')
})
it('keeps bilingual strings and placeholders aligned', () => {
  for (const pair of Object.values(messages)) {
    expect(pair.every((x) => x.length > 0)).toBe(true)
    expect(pair[0].match(/{{\w+}}/g)).toEqual(pair[1].match(/{{\w+}}/g))
  }
})
it('makes controls operable by keyboard', async () => {
  const user = userEvent.setup()
  let clicks = 0
  let value = ''
  render(
    <>
      <IconButton label="Open" onClick={() => clicks++}>
        +
      </IconButton>
      <Select label="Format" options={['png', 'jpeg']} value="png" onChange={(v) => (value = v)} />
    </>,
  )
  await user.tab()
  await user.keyboard('{Enter}')
  expect(clicks).toBe(1)
  await user.selectOptions(screen.getByRole('combobox'), 'jpeg')
  expect(value).toBe('jpeg')
})
it('deduplicates selected Windows paths', () => {
  const a: FileInfo = {
    name: 'x',
    size: 1,
    readable: true,
    symlink: false,
    modified: null,
    created: null,
    path: 'D:/A.png',
    mime: 'image/png',
    extension: 'png',
    kind: 'image',
    supported: true,
    recommended: [],
    properties: null,
    problem: null,
  }
  expect(mergeFiles([a], [{ ...a, path: 'd:/a.png' }])).toHaveLength(1)
})
