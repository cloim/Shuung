// src/art.ts의 그림으로 앱 아이콘과 기기별 아이콘 파일을 만든다. 그림을 고쳤을 때만 실행한다: pnpm icons
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { PICTURES, appIcon, deviceIcon } from '../src/art.ts'

const app = join(import.meta.dirname, '..')
const icons = join(app, 'src-tauri', 'icons')
const work = mkdtempSync(join(tmpdir(), 'shuung-icons-'))
mkdirSync(join(icons, 'devices'), { recursive: true })

function make(svg, ico, png) {
  const source = join(work, 'icon.svg')
  writeFileSync(source, svg)
  const tauri = join(app, 'node_modules', '@tauri-apps', 'cli', 'tauri.js')
  execFileSync(process.execPath, [tauri, 'icon', source, '-o', work], { stdio: 'ignore' })
  copyFileSync(join(work, 'icon.ico'), ico)
  copyFileSync(join(work, '128x128@2x.png'), png)
}

try {
  writeFileSync(join(icons, 'icon.svg'), appIcon() + '\n')
  make(appIcon(), join(icons, 'icon.ico'), join(icons, 'icon.png'))
  PICTURES.forEach((_, number) =>
    make(deviceIcon(number), join(icons, 'devices', `${number}.ico`), join(icons, 'devices', `${number}.png`)),
  )
} finally {
  rmSync(work, { recursive: true, force: true })
}
