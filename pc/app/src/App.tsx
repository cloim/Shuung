import { listen } from '@tauri-apps/api/event'
import { type CSSProperties, type ReactNode, useCallback, useEffect, useRef, useState } from 'react'
import { type Check, type Device, api } from './api'
import { Register } from './Register'
import { Settings } from './Settings'
import { Setup } from './Setup'
import { Button, Icon, Notice, Phone } from './ui'

/** 창을 다시 볼 때 이 시간이 지났으면 기기 상태를 새로 확인한다. */
const RECHECK_MS = 30_000

export function App() {
  const [checks, setChecks] = useState<Check[] | null>(null)
  const [setupOpen, setSetupOpen] = useState(false)
  const [devices, setDevices] = useState<Device[] | null>(null)
  const [error, setError] = useState('')
  const [registering, setRegistering] = useState(false)
  const [editing, setEditing] = useState<string | null>(null)
  const checkedAt = useRef(0)

  const loadDevices = useCallback(
    () =>
      api.devices().then(
        (list) => {
          setDevices(list)
          setError('')
        },
        (reason) => setError(String(reason)),
      ),
    [],
  )
  const checkEnvironment = useCallback(
    () => api.environment().then(setChecks, (reason) => setError(String(reason))),
    [],
  )
  const checkDevices = useCallback(() => {
    checkedAt.current = Date.now()
    return api.checkDevices().catch((reason) => setError(String(reason)))
  }, [])

  const ready = checks?.every((check) => check.state === 'ready') ?? false

  useEffect(() => {
    void loadDevices()
    void checkEnvironment()
    const stops = [listen('changed', loadDevices), listen('open-setup', () => setSetupOpen(true))]
    return () => stops.forEach((stop) => void stop.then((end) => end()))
  }, [loadDevices, checkEnvironment])

  useEffect(() => {
    if (ready) void checkDevices()
  }, [ready, checkDevices])

  useEffect(() => {
    const look = () => {
      if (Date.now() - checkedAt.current < RECHECK_MS) return
      void checkEnvironment()
      if (ready) void checkDevices()
    }
    window.addEventListener('focus', look)
    return () => window.removeEventListener('focus', look)
  }, [ready, checkDevices, checkEnvironment])

  if (!checks || !devices) {
    return (
      <main className="shelf" style={{ '--count': 1 } as CSSProperties}>
        <Spot phone={<Phone look="off" picture={0} />}>
          {error ? (
            <>
              <Notice>{error}</Notice>
              <div className="actions">
                <Button kind="primary" onClick={() => Promise.all([loadDevices(), checkEnvironment()])}>
                  다시 확인
                </Button>
              </div>
            </>
          ) : (
            <p className="status" role="status">
              <span className="spinner" /> 준비 상태를 확인하는 중
            </p>
          )}
        </Spot>
      </main>
    )
  }
  if (!ready || setupOpen) {
    return <Setup checks={checks} onCheck={checkEnvironment} onDone={() => setSetupOpen(false)} />
  }

  const edited = devices.find((device) => device.id === editing)
  return (
    <>
      <header className="top">
        <h1>내 휴대폰</h1>
        {devices.length > 0 && (
          <>
            <Button kind="link" onClick={checkDevices}>
              상태 확인
            </Button>
            <Button kind="link" onClick={() => setRegistering(true)}>
              휴대폰 등록
            </Button>
          </>
        )}
      </header>
      {error && <Notice>{error}</Notice>}
      <main>
        {devices.length === 0 ? (
          <div className="shelf" style={{ '--count': 1 } as CSSProperties}>
            <Spot phone={<Phone />}>
              <h2>아직 휴대폰이 없습니다</h2>
              <p className="status">휴대폰을 등록하면 여기에 놓입니다</p>
              <div className="actions">
                <Button kind="primary" onClick={() => setRegistering(true)}>
                  휴대폰 등록
                </Button>
              </div>
            </Spot>
          </div>
        ) : (
          <ul className="shelf" data-count={devices.length} style={{ '--count': devices.length } as CSSProperties}>
            {devices.map((device) => (
              <DeviceSpot key={device.id} device={device} onEdit={() => setEditing(device.id)} onCheck={checkDevices} />
            ))}
          </ul>
        )}
      </main>
      {registering && <Register devices={devices} onClose={() => setRegistering(false)} />}
      {edited && <Settings device={edited} onClose={() => setEditing(null)} />}
    </>
  )
}

/** 선반의 한 자리. 목록 밖에서 하나만 놓을 때 쓴다. */
function Spot({ phone, children }: { phone: ReactNode; children: ReactNode }) {
  return (
    <div className="spot">
      <div className="stand">{phone}</div>
      <div className="ground">{children}</div>
    </div>
  )
}

type DeviceSpotProps = { device: Device; onEdit: () => void; onCheck: () => unknown }

function DeviceSpot({ device, onEdit, onCheck }: DeviceSpotProps) {
  const { id, name, phase, health, picture } = device
  const blocked = phase === null && health.state === 'problem'
  const busy = phase === 'starting' || phase === 'closing' || (phase === null && health.state === 'checking')
  const working = { starting: '화면을 여는 중', running: 'PC에서 보는 중', closing: '화면을 닫는 중' }
  const idle = { unknown: '', checking: '확인하는 중', ready: '열 수 있습니다' }
  return (
    <li className="spot" aria-label={name}>
      <div className="stand">
        <Phone picture={picture} name={name} busy={busy} look={phase === 'running' ? 'window' : blocked ? 'off' : 'on'} />
      </div>
      <div className="ground">
        <h2 title={name}>{name}</h2>
        <p className="status" role="status">
          {busy && <span className="spinner" />}
          {phase ? working[phase] : health.state === 'problem' ? health.reason : idle[health.state]}
        </p>
        <div className="actions">
          {/* 상태가 바뀌어도 같은 단추로 두어 키보드 초점이 사라지지 않게 한다. */}
          <Button
            kind={blocked || phase === 'starting' ? 'plain' : 'primary'}
            disabled={phase === 'closing'}
            onClick={() => (blocked ? onCheck() : phase === 'starting' ? api.stop(id) : api.start(id))}
          >
            {blocked ? '다시 확인' : phase === 'starting' ? '취소' : phase ? '창 보기' : '화면 열기'}
          </Button>
          {phase === 'running' && <Button onClick={() => api.stop(id)}>닫기</Button>}
          <Button kind="round" label={`${name} 설정`} onClick={onEdit}>
            <Icon name="gear" />
          </Button>
        </div>
      </div>
    </li>
  )
}
