import { test, expect, chromium, type Page, type Browser } from '@playwright/test'
import { spawn, execFileSync } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { tmpdir } from 'node:os'
import { resolve, join } from 'node:path'
import { mkdirSync, readFileSync, copyFileSync, rmSync, readdirSync } from 'node:fs'
import { setTimeout as wait } from 'node:timers/promises'
import { once } from 'node:events'
import { createServer } from 'node:net'

async function launch(id: string, root: string, action: (p: Page, pid: number) => Promise<void>) {
  const sock = createServer()
  sock.listen(0, '127.0.0.1')
  await once(sock, 'listening')
  const addr = sock.address()
  if (!addr || typeof addr === 'string') throw Error('port unavailable')
  const port = addr.port
  sock.close()
  const child = spawn(resolve('target/debug/dropkit.exe'), [], {
    env: {
      ...process.env,
      DROPKIT_TEST_SESSION: id,
      WEBVIEW2_USER_DATA_FOLDER: join(root, 'webview'),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        '--remote-debugging-address=127.0.0.1 --remote-debugging-port=' + port,
    },
    stdio: 'inherit',
  })
  let browser: Browser | undefined
  let page: Page | undefined
  try {
    const url = 'http://127.0.0.1:' + port
    await expect
      .poll(
        async () =>
          fetch(url + '/json/version')
            .then((r) => r.ok)
            .catch(() => false),
        { timeout: 20000 },
      )
      .toBe(true)
    browser = await chromium.connectOverCDP(url)
    await expect.poll(() => browser?.contexts()[0]?.pages().length).toBeGreaterThan(0)
    page = browser.contexts()[0]!.pages()[0]!
    await expect(page.locator('aside')).toBeVisible()
    await action(page, child.pid!)
  } finally {
    if (page)
      await page
        .evaluate(() => Reflect.get(window, '__TAURI_INTERNALS__').invoke('quit'))
        .catch(() => undefined)
    await browser?.close().catch(() => undefined)
    for (let i = 0; i < 40 && child.exitCode === null; i++) await wait(100)
    if (child.exitCode === null) child.kill()
  }
}
function native(pid: number, mode: string, file: string) {
  execFileSync(
    'powershell.exe',
    ['-NoProfile', '-STA', '-File', 'scripts/windows-input.ps1', String(pid), mode, file],
    { timeout: 12000, stdio: 'inherit', windowsHide: true },
  )
}
test('native picker, OLE drop, images, restart, locale and theme', async () => {
  const id = randomUUID(),
    root = join(tmpdir(), 'dropkit-test-' + id)
  mkdirSync(root)
  const source = join(root, '彩色 图像.png')
  copyFileSync('apps/desktop/src-tauri/icons/icon.png', source)
  const original = readFileSync(source)
  try {
    await launch(id, root, async (p, pid) => {
      await p.getByRole('button', { name: /Browse files|选择文件/ }).click()
      native(pid, 'open', source)
      await expect(p.locator('.file-row')).toContainText('512 × 512')
      await p.getByRole('button', { name: /Clear selection|清空选择/ }).click()
      native(pid, 'drop', source)
      await expect(p.locator('.file-row')).toContainText('彩色 图像.png')
      await p.locator('.tool-main').first().click()
      await expect(p.locator('.thumb img')).toBeVisible()
      await p.getByRole('button', { name: /Preview output|预览输出/ }).click()
      await expect(p.locator('.columns .between small').first()).toContainText(/Result|处理结果/)
      await p.locator('.actionbar .primary').click()
      await expect(p.locator('.Completed')).toBeVisible()
      expect(readFileSync(source)).toEqual(original)
      expect(readdirSync(join(root, 'DropKit'))).toContain('彩色 图像.webp')
      expect(readFileSync(join(root, 'DropKit', '彩色 图像.webp')).toString('ascii', 8, 12)).toBe(
        'WEBP',
      )
      await p.getByRole('button', { name: /Settings|设置/ }).click()
      await p.locator('.preferences select').nth(0).selectOption('en-US')
      await expect(p.locator('h1')).toHaveText('Settings')
      await p.locator('.preferences select').nth(1).selectOption('dark')
      await expect(p.locator('html')).toHaveAttribute('data-theme', 'dark')
    })
    await launch(id, root, async (p) => {
      await expect(p.locator('html')).toHaveAttribute('data-theme', 'dark')
      await expect(p.locator('h1')).toHaveText('Workspace')
      await expect(p.locator('.Completed')).toBeVisible()
      await p.getByRole('button', { name: 'Settings' }).click()
      await p.locator('.preferences select').nth(0).selectOption('zh-CN')
      await expect(p.locator('h1')).toHaveText('设置')
      await p.locator('.preferences select').nth(1).selectOption('light')
      await expect(p.locator('html')).toHaveAttribute('data-theme', 'light')
    })
  } finally {
    rmSync(root, { recursive: true, force: true, maxRetries: 12, retryDelay: 250 })
  }
})
