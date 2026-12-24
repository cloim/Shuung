// 설치 파일을 만들어 GitHub 릴리스에 올린다. 설치된 앱은 여기의 latest.json으로 새 버전을 안다.
// package.json의 버전을 올려 main에 푸시한 뒤 실행한다: pnpm release [--dry-run]
// 서명 키는 TAURI_SIGNING_PRIVATE_KEY와 TAURI_SIGNING_PRIVATE_KEY_PASSWORD 환경 변수로 받는다.
import { execFileSync } from 'node:child_process'
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const app = join(import.meta.dirname, '..')
const dryRun = process.argv.includes('--dry-run')
const { version } = JSON.parse(readFileSync(join(app, 'package.json'), 'utf8'))
const tag = `v${version}`
const read = (command, ...args) => execFileSync(command, args, { cwd: app, encoding: 'utf8' }).trim()
const run = (command, ...args) => execFileSync(command, args, { cwd: app, stdio: 'inherit' })

function stop(reason) {
  console.error(reason)
  process.exit(1)
}

if (!process.env.TAURI_SIGNING_PRIVATE_KEY) stop('서명 키가 없습니다')
// 도우미 코드와 다른 파일이 담기지 않게 다시 빌드한다. 달라졌으면 아래의 커밋 확인에서 멈춘다.
run(process.execPath, join(import.meta.dirname, 'agent.mjs'))
if (!dryRun) {
  read('git', 'fetch', '--tags', 'origin', 'main')
  if (read('git', 'status', '--porcelain')) stop('커밋하지 않은 변경이 있습니다')
  if (read('git', 'rev-parse', 'HEAD') !== read('git', 'rev-parse', 'origin/main')) stop('main에 푸시한 커밋이 아닙니다')
  if (read('git', 'tag', '--list', tag)) stop(`${tag}은 이미 올렸습니다. package.json의 버전을 올려 주세요`)
}

run(process.execPath, join(app, 'node_modules', '@tauri-apps', 'cli', 'tauri.js'), 'build')

const target = JSON.parse(read('cargo', 'metadata', '--no-deps', '--format-version', '1', '--manifest-path', 'src-tauri/Cargo.toml')).target_directory
const bundle = join(target, 'release', 'bundle', 'nsis')
const built = join(bundle, `슈웅_${version}_x64-setup.exe`)
// GitHub은 파일 이름의 한글을 지우므로 이름을 바꿔 올린다. 서명은 내용에만 걸린다.
const installer = join(bundle, `Shuung_${version}_x64-setup.exe`)
copyFileSync(built, installer)
const latest = join(bundle, 'latest.json')
const manifest = {
  version,
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': {
      signature: readFileSync(`${built}.sig`, 'utf8').trim(),
      url: `https://github.com/cloim/Shuung/releases/download/${tag}/Shuung_${version}_x64-setup.exe`,
    },
  },
}
writeFileSync(latest, JSON.stringify(manifest, null, 2))
console.log(installer)

if (!dryRun) {
  const head = read('git', 'rev-parse', 'HEAD')
  run('gh', 'release', 'create', tag, installer, latest, '--target', head, '--title', `슈웅 ${tag}`, '--generate-notes')
}
