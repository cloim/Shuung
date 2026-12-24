import { type FormEvent, useRef, useState } from 'react'
import { type Access, type Device, type Options, api } from './api'
import { Button, Notice, Page, Phone, Split } from './ui'

type Choice<T = number | null> = [value: T, label: string]

const SIZES: Choice[] = [
  [1024, '보통'],
  [1600, '선명하게'],
  [null, '원본'],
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
  [10, '10분'],
  [30, '30분'],
  [60, '1시간'],
  [null, '그대로'],
]

const AGENT: Choice<Access>[] = [
  ['off', '안 함'],
  ['read', '보기만'],
  ['control', '보고 조작'],
]
const AGENT_HINTS = {
  read: '화면과 알림을 볼 수만 있습니다.',
  control: '화면을 보고 누르거나 글을 쓰고, 알림에 답장하고, 파일을 주고받습니다.',
}

/** 기기 하나의 이름, 화면 설정, 바로가기와 등록 삭제. */
export function Settings({ device, onClose }: { device: Device; onClose: () => void }) {
  const [name, setName] = useState(device.name)
  const [options, setOptions] = useState(device.options)
  const [agent, setAgent] = useState(device.agent)
  const [error, setError] = useState('')
  const [saving, setSaving] = useState(false)
  const [shortcut, setShortcut] = useState('')
  const [removing, setRemoving] = useState(false)
  const [more, setMore] = useState(device.options.extra !== '')
  const saved = useRef(device.options).current
  const set = (change: Partial<Options>) => setOptions((before) => ({ ...before, ...change }))

  const save = async (event: FormEvent) => {
    event.preventDefault()
    setSaving(true)
    setError('')
    try {
      await api.save(device.id, name, options, agent)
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
    <Page title={`${device.name} 설정`} onClose={onClose}>
      <form onSubmit={save}>
        <Split
          phone={<Phone picture={device.picture} />}
          note={
            <>
              <Button onClick={createShortcut}>바탕화면에 두기</Button>
              <p role="status" className={shortcut ? '' : 'tip'}>
                {shortcut
                  ? `바탕화면에 '${shortcut}' 바로가기를 만들었습니다`
                  : '작업 표시줄에 두려면 화면을 연 뒤 아이콘을 오른쪽 클릭해 고정하세요'}
              </p>
            </>
          }
        >
          <div className="body tight">
            <label className="name">
              <span>이름</span>
              <input value={name} maxLength={40} required onChange={(event) => setName(event.target.value)} />
            </label>
            <Pick label="선명도" choices={SIZES} saved={saved.max_size} value={options.max_size} onChange={(max_size) => set({ max_size })} />
            <Pick
              label="인터넷 사용량"
              choices={RATES}
              saved={saved.video_mbps}
              value={options.video_mbps}
              onChange={(rate) => set({ video_mbps: rate ?? saved.video_mbps })}
            />
            <Pick label="움직임" choices={SPEEDS} saved={saved.max_fps} value={options.max_fps} onChange={(max_fps) => set({ max_fps })} />
            <Toggle label="보는 동안 휴대폰 화면 끄기" value={options.turn_screen_off} onChange={(on) => set({ turn_screen_off: on })} />
            <Toggle
              label="창을 닫으면 휴대폰 잠그기"
              value={options.power_off_on_close}
              onChange={(on) => set({ power_off_on_close: on })}
            />
            <Toggle label="휴대폰 소리를 PC로 듣기" value={options.audio} onChange={(on) => set({ audio: on })} />
            <Toggle
              label="PC 키보드를 휴대폰에 꽂은 것처럼 쓰기"
              value={options.physical_keyboard}
              onChange={(on) => set({ physical_keyboard: on })}
            />
            <Pick
              label="저절로 잠기는 시간"
              choices={TIMEOUTS}
              saved={saved.screen_timeout_minutes}
              value={options.screen_timeout_minutes}
              onChange={(screen_timeout_minutes) => set({ screen_timeout_minutes })}
            />
            <Pick label="이 PC의 AI 에이전트" choices={AGENT} saved={device.agent} value={agent} onChange={setAgent} />
            {agent !== 'off' && (
              <p className="hint">
                {AGENT_HINTS[agent]} 금융과 비밀번호 앱은 보거나 만지지 못합니다. 휴대폰의 슈웅에서 연결 대기를 끄면 바로 멈춥니다
              </p>
            )}
            <div className="line">
              <Button kind="link" expanded={more} onClick={() => setMore(!more)}>
                추가 옵션
              </Button>
              {device.phase ? (
                <span className="hint">화면을 닫은 뒤에 등록을 삭제할 수 있습니다</span>
              ) : (
                <Button kind="link" onClick={() => setRemoving(true)}>
                  <span className="bad">등록 삭제</span>
                </Button>
              )}
            </div>
            {more && (
              <label className="extra" ref={(element) => element?.scrollIntoView?.({ block: 'nearest' })}>
                <span>scrcpy 옵션을 띄어쓰기로 구분해 적습니다</span>
                <input
                  value={options.extra}
                  spellCheck={false}
                  autoComplete="off"
                  placeholder="--always-on-top"
                  onChange={(event) => set({ extra: event.target.value })}
                />
              </label>
            )}
          </div>
          <footer>
            {error && <Notice>{error}</Notice>}
            {!error && device.phase && <p className="hint">바꾼 화면 설정은 다음에 열 때 적용됩니다</p>}
            <Button onClick={onClose}>취소</Button>
            <Button kind="primary" submit busy={saving}>
              저장
            </Button>
          </footer>
        </Split>
      </form>
    </Page>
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
    <Page title={`${device.name} 등록 삭제`} onClose={onBack}>
      <Split phone={<Phone picture={device.picture} look="off" />} note={<p>{device.name}</p>}>
        <div className="body">
          <h1>{device.name} 등록을 삭제할까요?</h1>
          <p>이 PC에서 더는 이 휴대폰을 열 수 없습니다. 다시 쓰려면 등록을 처음부터 해야 합니다</p>
          <p>휴대폰의 슈웅 앱에서도 이 PC를 등록 해제해 주세요</p>
        </div>
        <footer>
          {error && <Notice>{error}</Notice>}
          <Button onClick={onBack}>취소</Button>
          <Button kind="danger" onClick={remove}>
            삭제
          </Button>
        </footer>
      </Split>
    </Page>
  )
}

type PickProps<T> = {
  label: string
  choices: Choice<T>[]
  /** 설정을 열었을 때 저장돼 있던 값 */
  saved: T
  value: T
  onChange: (value: T) => void
}

function Pick<T extends string | number | null>({ label, choices, saved, value, onChange }: PickProps<T>) {
  // 목록에 없는 값이 저장돼 있으면 그 값도 고를 수 있게 둔다. 다른 것을 눌러 봐도 되돌아올 수 있다.
  const known = choices.some(([choice]) => choice === saved)
  const shown: Choice<T>[] = known ? choices : [...choices, [saved, `직접 정한 값 (${saved})`]]
  return (
    <fieldset className="line">
      <legend>{label}</legend>
      <div className="segments">
        {shown.map(([choice, text]) => (
          <label key={String(choice)}>
            <input type="radio" name={label} checked={choice === value} onChange={() => onChange(choice)} />
            <span>{text}</span>
          </label>
        ))}
      </div>
    </fieldset>
  )
}

function Toggle({ label, value, onChange }: { label: string; value: boolean; onChange: (on: boolean) => void }) {
  return (
    <label className="line toggle">
      <span>{label}</span>
      <input type="checkbox" role="switch" checked={value} onChange={(event) => onChange(event.target.checked)} />
    </label>
  )
}
