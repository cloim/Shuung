import { listen } from '@tauri-apps/api/event'
import { useCallback, useEffect, useRef, useState } from 'react'
import { type Check, type Device, api } from './api'
import { Register } from './Register'
import { Settings } from './Settings'
import { Setup } from './Setup'
import { Button, DeviceIcon, Icon, Notice } from './ui'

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
    () => api.devices().then(setDevices, (reason) => setError(String(reason))),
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

  if (error && !devices) return <main className="center"><Notice>{error}</Notice></main>
  if (!checks || !devices) return <main className="center"><span className="spinner large" role="status" aria-label="준비 상태 확인 중" /></main>
  if (!ready || setupOpen) {
    return <Setup checks={checks} onCheck={checkEnvironment} onDone={() => setSetupOpen(false)} />
  }

  const edited = devices.find((device) => device.id === editing)
  return (
    <>
      <header className="top">
        <h1>내 휴대폰</h1>
        <Button label="상태 다시 확인" onClick={checkDevices}>
          <Icon name="refresh" />
        </Button>
        <Button kind={devices.length ? 'plain' : 'primary'} onClick={() => setRegistering(true)}>
          휴대폰 등록
        </Button>
      </header>
      <main>
        {error && <Notice>{error}</Notice>}
        {devices.length === 0 ? (
          <p className="empty">등록한 휴대폰이 없습니다</p>
        ) : (
          <ul className="devices">
            {devices.map((device) => (
              <DeviceCard key={device.id} device={device} onEdit={() => setEditing(device.id)} />
            ))}
          </ul>
        )}
      </main>
      {registering && <Register onClose={() => setRegistering(false)} />}
      {edited && <Settings device={edited} onClose={() => setEditing(null)} />}
    </>
  )
}

function DeviceCard({ device, onEdit }: { device: Device; onEdit: () => void }) {
  const { id, name, phase, health } = device
  return (
    <li className="card" aria-label={name}>
      <DeviceIcon color={device.color} />
      <div className="about">
        <h2>{name}</h2>
        <Status device={device} />
      </div>
      <div className="actions">
        {phase === null && (
          <Button kind="primary" onClick={() => api.start(id)}>
            화면 열기
          </Button>
        )}
        {phase === 'starting' && <Button onClick={() => api.stop(id)}>취소</Button>}
        {phase === 'running' && (
          <>
            <Button kind="primary" onClick={() => api.start(id)}>
              창 보기
            </Button>
            <Button onClick={() => api.stop(id)}>화면 닫기</Button>
          </>
        )}
        <Button label={`${name} 설정`} onClick={onEdit}>
          <Icon name="gear" />
        </Button>
      </div>
      {phase === null && health.state === 'problem' && <Notice>{health.reason}</Notice>}
    </li>
  )
}

function Status({ device: { model, phase, health } }: { device: Device }) {
  const working = { starting: '화면을 여는 중', running: '화면이 열려 있음', closing: '화면을 닫는 중' }
  const idle = { unknown: '', checking: '연결 확인 중', ready: '연결할 수 있음', problem: '연결할 수 없음' }
  const text = phase ? working[phase] : idle[health.state]
  const busy = phase === 'starting' || phase === 'closing' || (!phase && health.state === 'checking')
  return (
    <p className={`status ${phase ?? health.state}`} role="status">
      {busy ? <span className="spinner" /> : text && <span className="dot" />}
      <span>{text || model}</span>
      {text && <span className="model">{model}</span>}
    </p>
  )
}
