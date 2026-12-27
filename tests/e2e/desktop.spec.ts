import { AxeBuilder } from '@axe-core/playwright'
import { test, expect, chromium, type Page, type Browser } from '@playwright/test'
import { spawn, execFileSync } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { tmpdir } from 'node:os'
import { resolve, join } from 'node:path'
import { writeFileSync, mkdirSync, readFileSync, copyFileSync, rmSync, readdirSync } from 'node:fs'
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
      await expect(p.locator('.file-row img.file-thumb')).toHaveAttribute(
        'src',
        /^data:image\/png;base64,/,
      )
      await p.locator('.tool-main').first().click()
      await expect(p.locator('.thumb img')).toBeVisible()
      await p.getByRole('button', { name: /Preview output|预览输出/ }).click()
      await expect(p.locator('.columns .between small').first()).toContainText(/Result|处理结果/)
      await p.locator('.actionbar .primary').click()
      await expect(p.locator('.task-row.data .Completed')).toBeVisible()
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
      await expect(p.locator('.task-row.data .Completed')).toBeVisible()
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

function pdfFixture() {
  const objects = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 400 480] /Resources << >> >>',
    '<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>',
    '<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>',
    '<< /Length 18 >>\nstream\n0 0 80 80 re S\nq Q\nendstream',
  ]
  let out = '%PDF-1.4\n'
  const offsets = []
  for (const [n, o] of objects.entries()) {
    offsets.push(out.length)
    out += String(n + 1) + ' 0 obj\n' + o + '\nendobj\n'
  }
  const start = out.length
  out +=
    'xref\n0 6\n0000000000 65535 f \n' +
    offsets.map((n) => String(n).padStart(10, '0') + ' 00000 n \n').join('')
  return out + 'trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n' + start + '\n%%EOF\n'
}
test('real PDF split, rename preview and checksum results', async () => {
  const id = randomUUID(),
    root = join(tmpdir(), 'dropkit-test-' + id)
  mkdirSync(root)
  const pdf = join(root, '双页 1.pdf')
  writeFileSync(pdf, pdfFixture())
  try {
    await launch(id, root, async (p, pid) => {
      native(pid, 'drop', pdf)
      await expect(p.locator('.file-row')).toContainText('2 ')
      const tool = (name: RegExp) => p.locator('.tool-main').filter({ hasText: name }).click()
      const home = () => p.locator('nav button').first().click()
      await tool(/拆分 PDF|Split PDF/)
      await p.locator('.actionbar .primary').click()
      await expect(p.locator('.task-row.data .Completed')).toHaveCount(1)
      expect(readdirSync(join(root, 'DropKit')).filter((x) => x.endsWith('.pdf'))).toHaveLength(2)
      await home()
      await tool(/批量重命名|Batch rename/)
      await p.getByLabel(/前缀|Prefix/).fill('copy-')
      await expect(p.locator('.mapping')).toContainText('copy-双页 1.pdf')
      await p.locator('.actionbar .primary').click()
      await expect(p.locator('.task-row.data .Completed')).toHaveCount(2)
      expect(readFileSync(join(root, 'DropKit', 'copy-双页 1.pdf'), 'utf8')).toEqual(pdfFixture())
      await home()
      await tool(/文件校验|Checksums/)
      await p.locator('.actionbar .primary').click()
      await expect(p.locator('.task-row.data .Completed')).toHaveCount(3)
      await p.locator('.data .file-name').first().click()
      await expect(p.getByRole('button', { name: /复制校验值|Copy digest/ })).toBeVisible()
      await p.keyboard.press('Escape')
      await expect(p.getByRole('dialog')).toHaveCount(0)
    })
  } finally {
    rmSync(root, { recursive: true, force: true, maxRetries: 12, retryDelay: 250 })
  }
})
test('workflow editor persists and runs the real web image sequence', async () => {
  const id = randomUUID(),
    root = join(tmpdir(), 'dropkit-test-' + id)
  mkdirSync(root)
  const file = join(root, 'web input.png')
  copyFileSync('apps/desktop/src-tauri/icons/icon.png', file)
  try {
    await launch(id, root, async (p, pid) => {
      await p
        .locator('nav button')
        .filter({ hasText: /自动化工作流|Workflows/ })
        .first()
        .click()
      await p
        .locator('select[aria-label]')
        .filter({ has: p.locator('option[value="web"]') })
        .selectOption('web')
      await expect(p.locator('.flow-step')).toHaveCount(4)
      const handle = p.locator('.drag-handle').first()
      const target = p.locator('.flow-step').nth(1)
      await handle.dragTo(target)
      await expect(p.locator('.flow-step').first()).toContainText(
        /清理图片元数据|Remove image metadata/,
      )
      await p.getByRole('button', { name: /下移 1|Move down 1/ }).click()
      await p.getByRole('button', { name: /保存工作流|Save workflow/ }).click()
      await expect(p.locator('.flow-steps + div + div')).toContainText(/保存成功|Saved/)
      native(pid, 'drop', file)
      await p.locator('.actionbar .primary').click()
      await expect(p.locator('.task-row.data .Completed')).toHaveCount(1, { timeout: 15000 })
      expect(readdirSync(join(root, 'DropKit'))).toEqual(['web input.webp'])
      expect(readFileSync(join(root, 'DropKit', 'web input.webp')).toString('ascii', 8, 12)).toBe(
        'WEBP',
      )
      await p
        .locator('nav button')
        .filter({ hasText: /自动化工作流|Workflows/ })
        .first()
        .click()
      await p.getByRole('button', { name: /导入 JSON|Import JSON/ }).click()
      native(pid, 'open', resolve('docs/user-guide/workflows/binder.json'))
      await expect(p.locator('.flow-step')).toHaveCount(2)
    })
  } finally {
    rmSync(root, { recursive: true, force: true, maxRetries: 12, retryDelay: 250 })
  }
})

function fixtureMedia(root: string) {
  const bin = process.env.DROPKIT_TEST_MEDIA
  if (!bin) throw Error('DROPKIT_TEST_MEDIA must be a trusted local FFmpeg directory')
  const encode = (args: string[]) =>
    execFileSync(join(bin, 'ffmpeg.exe'), ['-v', 'error', '-nostdin', '-n', ...args], {
      timeout: 20000,
      windowsHide: true,
    })
  const video = join(root, '-彩色 测试.mp4')
  const audio = join(root, '测试 音轨.wav')
  encode([
    '-f',
    'lavfi',
    '-i',
    'testsrc2=size=320x180:rate=24',
    '-f',
    'lavfi',
    '-i',
    'sine=frequency=440:sample_rate=44100',
    '-t',
    '2',
    '-c:v',
    'libx264',
    '-c:a',
    'aac',
    video,
  ])
  encode(['-i', video, '-vn', audio])
  return { video, audio, bin }
}

async function connectEngine(p: Page, pid: number, bin: string) {
  await p.locator('nav.bottom button').first().click()
  await p.getByRole('button', { name: /选择 FFmpeg|Select FFmpeg/ }).click()
  native(pid, 'open', resolve(bin, 'ffmpeg.exe'))
  native(pid, 'ok', '.')
  await expect(p.getByRole('button', { name: /断开|Disconnect/ })).toBeVisible({ timeout: 30000 })
}

test('local media tools produce decodable outputs under WebView2', async () => {
  test.skip(
    !process.env.DROPKIT_TEST_MEDIA,
    'Set DROPKIT_TEST_MEDIA to a trusted local engine directory',
  )
  const id = randomUUID(),
    root = join(tmpdir(), 'dropkit-test-' + id)
  mkdirSync(root)
  try {
    const { video, bin } = fixtureMedia(root)
    const original = readFileSync(video)
    await launch(id, root, async (p, pid) => {
      native(pid, 'drop', video)
      await expect(p.locator('.file-row .danger')).toBeVisible()
      await connectEngine(p, pid, bin)
      const home = () => p.locator('nav button').first().click()
      for (const [i, tool, fmt] of [
        [1, /视频转换|Convert video/, 'mkv'],
        [2, /提取音频|Extract audio/, 'mp3'],
      ] as const) {
        await home()
        await expect(p.locator('.file-row')).toContainText('320 × 180')
        await p.locator('.tool-main').filter({ hasText: tool }).click()
        await p.locator('.columns select').first().selectOption(fmt)
        await p.locator('.actionbar .primary').click()
        await expect(p.locator('.task-row.data .Completed')).toHaveCount(i, { timeout: 30000 })
        const dest = join(root, 'DropKit', '-彩色 测试.' + fmt)
        const output = execFileSync(
          join(bin, 'ffprobe.exe'),
          ['-v', 'error', '-show_entries', 'stream=codec_type', '-of', 'csv=p=0', '-i', dest],
          { encoding: 'utf8', windowsHide: true },
        )
        expect(output).toContain('audio')
        expect(output.includes('video')).toBe(fmt === 'mkv')
        execFileSync(
          join(bin, 'ffmpeg.exe'),
          ['-v', 'error', '-nostdin', '-xerror', '-i', dest, '-f', 'null', '-'],
          { timeout: 18000, windowsHide: true },
        )
      }
      expect(readFileSync(video)).toEqual(original)
      expect(readdirSync(join(root, 'DropKit')).sort()).toEqual([
        '-彩色 测试.mkv',
        '-彩色 测试.mp3',
      ])
    })
  } finally {
    rmSync(root, { recursive: true, force: true, maxRetries: 12, retryDelay: 250 })
  }
})
test('desktop accessibility and layout across navigation, editors and device scales', async () => {
  test.setTimeout(260000)
  const id = randomUUID(),
    root = join(tmpdir(), 'dropkit-test-' + id)
  mkdirSync(root)
  const image = join(root, '实际图片.png')
  const pdf = join(root, '两页.pdf')
  copyFileSync('apps/desktop/src-tauri/icons/icon.png', image)
  writeFileSync(pdf, pdfFixture())
  const problems: string[] = []
  let checks = 0
  try {
    const media = process.env.DROPKIT_TEST_MEDIA ? fixtureMedia(root) : undefined
    await launch(id, root, async (p, pid) => {
      p.on('pageerror', (e) => problems.push(e.message))
      const dev = await p.context().newCDPSession(p)
      const nav = p.locator('nav button')
      const audit = async (name: string, deep = true) => {
        await p.evaluate(() => new Promise<void>((r) => requestAnimationFrame(() => r())))
        const overflow = await p.evaluate(() =>
          Array.from(
            document.querySelectorAll<HTMLElement>(
              '.shell,main,.scroll,.row,.pair,.stack,nav,.actionbar,button,label,.tool-main,.file-row,.panel,footer,.task-row',
            ),
          )
            .filter(
              (e) =>
                e.scrollWidth > e.clientWidth + 3 &&
                e.offsetWidth > 0 &&
                getComputedStyle(e).overflowX === 'visible',
            )
            .map((e) => e.className || e.tagName),
        )
        if (overflow.length) problems.push(name + ' overflow ' + overflow.join(','))
        if (deep) {
          const result = await new AxeBuilder({ page: p }).setLegacyMode(true).analyze()
          for (const v of result.violations)
            problems.push(
              name +
                ' ' +
                v.id +
                ' ' +
                v.nodes[0]?.target.join(' ') +
                ' ' +
                v.nodes[0]?.failureSummary?.slice(0, 240),
            )
        }
        checks++
      }
      if (media) await connectEngine(p, pid, media.bin)
      for (const [lang, theme, zoom, dpi] of [
        ['zh-CN', 'light', '100%', 1],
        ['en-US', 'dark', '100%', 2],
        ['zh-CN', 'dark', '125%', 1.25],
        ['en-US', 'light', '150%', 1.5],
      ] as const) {
        await dev.send('Emulation.setDeviceMetricsOverride', {
          width: dpi === 1 ? 1200 : 960,
          height: dpi === 1 ? 755 : 600,
          deviceScaleFactor: dpi,
          mobile: false,
        })
        await nav.nth(9).click()
        await p.getByLabel(/语言|Language/).selectOption(lang)
        await p.getByLabel(/主题|Theme/).selectOption(theme)
        await p.getByLabel(/界面缩放|Interface scale/).selectOption(zoom)
        await expect(p.locator('html')).toHaveAttribute('lang', lang)
        await expect(p.locator('html')).toHaveAttribute('data-theme', theme)
        await expect(nav).toHaveCount(11)
        const prefix = lang + ' ' + theme + ' ' + zoom + ' '
        for (let i = 0; i < 11; i++) {
          await nav.nth(i).click()
          await audit(prefix + 'page ' + i, zoom === '100%')
        }
        for (const [i, source] of [image, media?.video, media?.audio, pdf, image].entries()) {
          if (!source) continue
          await nav.first().click()
          native(pid, 'drop', source)
          await expect(p.locator('.file-row')).toHaveCount(1)
          await expect(p.locator('.file-row .danger')).toHaveCount(0)
          await nav.nth(i + 1).click()
          const tools = p.locator('.tool-main:enabled')
          const n = await tools.count()
          expect(n).toBeGreaterThan(0)
          for (let j = 0; j < n; j++) {
            await tools.nth(j).click()
            await expect(p.locator('.columns')).toBeVisible()
            const adv = p.getByRole('checkbox', { name: /专业模式|Advanced/ })
            if (await adv.count()) await adv.check()
            const title = await p.locator('h1').innerText()
            await audit(prefix + title, zoom === '100%')
            await nav.nth(i + 1).click()
          }
          await p.getByRole('button', { name: /清空选择|Clear selection/ }).click()
        }
      }
    })
    console.log(checks + ' layout states checked')
    expect(problems).toEqual([])
  } finally {
    rmSync(root, { recursive: true, force: true, maxRetries: 12, retryDelay: 250 })
  }
})
