// 휴대폰에서 도는 도우미(android/agent)를 빌드해 PC 프로그램에 담는다: pnpm agent
// JDK 17이 필요하다. 다른 버전이 기본이면 JAVA_HOME으로 정한다.
import { execFileSync } from 'node:child_process'
import { copyFileSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dirname, '..', '..', '..')
const android = join(root, 'android')
// Windows의 gradlew.bat은 셸로만 실행할 수 있다. 인자는 모두 정해진 값이다.
execFileSync(process.platform === 'win32' ? '.\\gradlew.bat' : './gradlew', [':agent:testReleaseUnitTest', ':agent:assembleRelease', '-q'], {
  cwd: android,
  stdio: 'inherit',
  shell: process.platform === 'win32',
})
copyFileSync(join(android, 'agent/build/outputs/apk/release/agent-release-unsigned.apk'), join(root, 'pc/src/agent.jar'))
