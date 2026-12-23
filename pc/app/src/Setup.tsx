import { useEffect, useState } from 'react'
import { type Check, api } from './api'
import { Button, Icon, Notice, Phone, Split } from './ui'

const NAMES = { tailscale: 'Tailscale', scrcpy: 'scrcpy', adb: 'adb' }
const PURPOSES = {
  tailscale: '휴대폰과 PC를 안전하게 이어 줍니다',
  scrcpy: '휴대폰 화면을 PC 창으로 보여 줍니다',
  adb: '휴대폰을 조작하는 도구로, scrcpy에 함께 들어 있습니다',
}
const STATES = { ready: '준비됨', missing: '필요', outdated: '업데이트 필요', off: '꺼져 있음', failed: '확인 실패' }

/** PC에 필요한 것이 다 있는지 보여 주고, 빠진 것마다 할 일을 안내한다. */
export function Setup({ checks, onCheck, onDone }: { checks: Check[]; onCheck: () => Promise<void>; onDone: () => void }) {
  const [error, setError] = useState('')
  const ready = checks.every((check) => check.state === 'ready')
  const scrcpyReady = checks.some((check) => check.item === 'scrcpy' && check.state === 'ready')

  // 설치하고 돌아오면 다시 누르지 않아도 확인한다.
  useEffect(() => {
    if (ready) return
    const look = () => void onCheck()
    window.addEventListener('focus', look)
    return () => window.removeEventListener('focus', look)
  }, [ready, onCheck])

  const open = (item: Check['item']) => api.openPage(item).catch((reason) => setError(String(reason)))
  const choose = async () => {
    setError('')
    try {
      if (await api.chooseScrcpy()) await onCheck()
    } catch (reason) {
      setError(String(reason))
    }
  }

  return (
    <main>
      <Split phone={<Phone picture={0} look={ready ? 'window' : 'off'} name="슈웅" />}>
        <div className="body">
          <h1>{ready ? 'PC 준비가 끝났습니다' : 'PC에 필요한 것을 준비해 주세요'}</h1>
          <ul className="needs">
            {checks.map(({ item, state, detail }) => (
              <li key={item} aria-label={NAMES[item]}>
                <h2>{NAMES[item]}</h2>
                <span className={`badge ${state}`}>
                  <Icon name={state === 'ready' ? 'check' : 'warn'} />
                  {STATES[state]}
                  {detail && state !== 'failed' && ` (${detail})`}
                </span>
                <p>{PURPOSES[item]}</p>
                {state !== 'ready' && (
                  <div className="fix">
                    <Help item={item} state={state} detail={detail} scrcpyReady={scrcpyReady} />
                    {item === 'tailscale' && state === 'missing' && (
                      <Button onClick={() => open(item)}>다운로드 페이지 열기</Button>
                    )}
                    {item === 'scrcpy' && (
                      <>
                        <Button onClick={() => open(item)}>다운로드 페이지 열기</Button>
                        <Button onClick={choose}>scrcpy.exe 고르기</Button>
                      </>
                    )}
                    {item === 'adb' && scrcpyReady && <Button onClick={choose}>scrcpy.exe 고르기</Button>}
                  </div>
                )}
              </li>
            ))}
          </ul>
        </div>
        <footer>
          {error && <Notice>{error}</Notice>}
          <Button onClick={onCheck}>다시 확인</Button>
          <Button kind="primary" disabled={!ready} onClick={onDone}>
            시작하기
          </Button>
        </footer>
      </Split>
    </main>
  )
}

function Help({ item, state, detail, scrcpyReady }: Check & { scrcpyReady: boolean }) {
  if (item === 'tailscale') {
    if (state === 'off') return <p>화면 오른쪽 아래 작업 표시줄에서 Tailscale 아이콘을 눌러 로그인하고 연결을 켜 주세요</p>
    if (state === 'missing') return <p>설치한 뒤 휴대폰과 같은 계정으로 로그인해 주세요</p>
    return <p>{detail}</p>
  }
  if (item === 'adb') {
    return <p>{scrcpyReady ? 'adb.exe가 함께 들어 있는 scrcpy 폴더를 골라 주세요' : 'scrcpy를 준비하면 함께 준비됩니다'}</p>
  }
  if (state === 'failed') return <p>{detail}. 다른 위치에 있으면 직접 골라 주세요</p>
  return (
    <p>
      내려받을 파일은 scrcpy-win64로 시작하는 zip입니다. 압축을 푼 뒤 그 안의 scrcpy.exe를 골라 주세요
    </p>
  )
}
