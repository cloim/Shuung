import { type FormEvent, useState } from 'react'
import { type Device, type Options, api } from './api'
import { Button, Modal, Notice } from './ui'

type Choice = [value: number | null, label: string]

const SIZES: Choice[] = [
  [1024, '보통 (빠름)'],
  [1600, '선명하게'],
  [null, '휴대폰 화면 그대로'],
]
const RATES: Choice[] = [
  [2, '적게'],
  [4, '보통'],
  [8, '많이'],
]
const SPEEDS: Choice[] = [
  [30, '보통'],
  [45, '부드럽게'],
  [60, '아주 부드럽게'],
  [null, '제한 없음'],
]
const TIMEOUTS: Choice[] = [
  [null, '휴대폰 설정대로'],
  [10, '10분 뒤'],
  [30, '30분 뒤'],
  [60, '1시간 뒤'],
]

/** 기기 하나의 이름, 화면 설정, 바로가기와 등록 삭제. */
export function Settings({ device, onClose }: { device: Device; onClose: () => void }) {
  const [name, setName] = useState(device.name)
  const [options, setOptions] = useState(device.options)
  const [error, setError] = useState('')
  const [saving, setSaving] = useState(false)
  const [shortcut, setShortcut] = useState('')
  const [removing, setRemoving] = useState(false)
  const set = (change: Partial<Options>) => setOptions((before) => ({ ...before, ...change }))

  const save = async (event: FormEvent) => {
    event.preventDefault()
    setSaving(true)
    setError('')
    try {
      await api.save(device.id, name, options)
      onClose()
    } catch (reason) {
      setError(String(reason))
      setSaving(false)
    }
  }
  const createShortcut = async () => {
    setError('')
    try {
      setShortcut(await api.createShortcut(device.id))
    } catch (reason) {
      setError(String(reason))
    }
  }

  if (removing) return <Remove device={device} onBack={() => setRemoving(false)} onClose={onClose} />
  return (
    <Modal title={`${device.name} 설정`} onClose={onClose}>
      <form onSubmit={save}>
        <div className="body">
          <label className="field">
            <span>이름</span>
            <input value={name} maxLength={40} required onChange={(event) => setName(event.target.value)} />
          </label>

          <h3>화면</h3>
          <div className="fields">
            <Select label="선명도" choices={SIZES} value={options.max_size} onChange={(max_size) => set({ max_size })} />
            <Select
              label="인터넷 사용량"
              choices={RATES}
              value={options.video_mbps}
              onChange={(rate) => set({ video_mbps: rate ?? 2 })}
            />
            <Select label="움직임" choices={SPEEDS} value={options.max_fps} onChange={(max_fps) => set({ max_fps })} />
          </div>

          <h3>PC에서 쓰는 동안</h3>
          <Toggle label="휴대폰 화면은 꺼 두기" value={options.turn_screen_off} onChange={(on) => set({ turn_screen_off: on })} />
          <Toggle
            label="PC 창을 닫으면 휴대폰도 잠그기"
            value={options.power_off_on_close}
            onChange={(on) => set({ power_off_on_close: on })}
          />
          <Toggle label="휴대폰 소리를 PC로 듣기" value={options.audio} onChange={(on) => set({ audio: on })} />
          <Toggle
            label="PC 키보드를 휴대폰에 꽂은 것처럼 쓰기"
            value={options.physical_keyboard}
            onChange={(on) => set({ physical_keyboard: on })}
          />
          <Select
            label="쓰지 않으면 자동으로 잠그기"
            choices={TIMEOUTS}
            value={options.screen_timeout_minutes}
            onChange={(screen_timeout_minutes) => set({ screen_timeout_minutes })}
          />

          <details open={options.extra !== ''}>
            <summary>추가 옵션</summary>
            <label className="field">
              <span>scrcpy 옵션을 띄어쓰기로 구분해 적습니다</span>
              <input
                value={options.extra}
                spellCheck={false}
                autoComplete="off"
                placeholder="--always-on-top"
                onChange={(event) => set({ extra: event.target.value })}
              />
            </label>
          </details>

          <h3>바로 열기</h3>
          <div className="row">
            <p>
              {shortcut
                ? `바탕화면에 '${shortcut}' 바로가기를 만들었습니다`
                : '바탕화면 아이콘을 눌러 이 휴대폰 화면을 바로 엽니다'}
            </p>
            <Button onClick={createShortcut}>바탕화면에 바로가기 만들기</Button>
          </div>
          <p className="hint">
            작업 표시줄에 두려면 화면을 연 뒤 작업 표시줄의 {device.name} 아이콘을 오른쪽 클릭해 고정하세요
          </p>

          <h3>등록 삭제</h3>
          <div className="row">
            <p>{device.phase ? '화면을 먼저 닫아야 삭제할 수 있습니다' : '이 PC에서 더는 이 휴대폰을 열 수 없게 됩니다'}</p>
            <Button kind="danger" disabled={device.phase !== null} onClick={() => setRemoving(true)}>
              등록 삭제
            </Button>
          </div>
        </div>
        <footer>
          {error && <Notice>{error}</Notice>}
          {!error && device.phase && <p className="hint">바꾼 화면 설정은 다음에 열 때 적용됩니다</p>}
          <Button onClick={onClose}>취소</Button>
          <Button kind="primary" submit busy={saving}>
            저장
          </Button>
        </footer>
      </form>
    </Modal>
  )
}

function Remove({ device, onBack, onClose }: { device: Device; onBack: () => void; onClose: () => void }) {
  const [error, setError] = useState('')
  const remove = async () => {
    try {
      await api.remove(device.id)
      onClose()
    } catch (reason) {
      setError(String(reason))
    }
  }
  return (
    <Modal title={`${device.name} 등록을 삭제할까요?`} onClose={onBack}>
      <div className="body">
        <p>다시 쓰려면 휴대폰 등록을 처음부터 해야 합니다</p>
        <p>휴대폰의 슈웅 앱에서도 이 PC를 등록 해제해 주세요</p>
        {error && <Notice>{error}</Notice>}
      </div>
      <footer>
        <Button onClick={onBack}>취소</Button>
        <Button kind="danger" onClick={remove}>
          삭제
        </Button>
      </footer>
    </Modal>
  )
}

type SelectProps = { label: string; choices: Choice[]; value: number | null; onChange: (value: number | null) => void }

function Select({ label, choices, value, onChange }: SelectProps) {
  // 목록에 없는 값이 저장돼 있어도 다른 값으로 바뀌어 보이지 않게 한다.
  const known = choices.some(([choice]) => choice === value)
  const shown: Choice[] = known ? choices : [...choices, [value, `직접 정한 값 (${value})`]]
  return (
    <label className="field">
      <span>{label}</span>
      <select value={String(value)} onChange={(event) => onChange(event.target.value === 'null' ? null : Number(event.target.value))}>
        {shown.map(([choice, text]) => (
          <option key={String(choice)} value={String(choice)}>
            {text}
          </option>
        ))}
      </select>
    </label>
  )
}

function Toggle({ label, value, onChange }: { label: string; value: boolean; onChange: (on: boolean) => void }) {
  return (
    <label className="choice">
      <input type="checkbox" checked={value} onChange={(event) => onChange(event.target.checked)} />
      <span>{label}</span>
    </label>
  )
}
