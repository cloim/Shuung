import { listen } from '@tauri-apps/api/event'
import { type FormEvent, useCallback, useEffect, useState } from 'react'
import { type Device, type Phone as Found, api } from './api'
import { Button, Notice, Page, Phone, Split } from './ui'

type Step = 'searching' | 'choosing' | 'waiting' | 'done'

/** 슈웅 앱이 열린 휴대폰을 찾아 등록한다. 주소와 코드는 입력받지 않는다. */
export function Register({ devices, onClose }: { devices: Device[]; onClose: () => void }) {
  const [step, setStep] = useState<Step>('searching')
  const [phones, setPhones] = useState<Found[]>([])
  const [chosen, setChosen] = useState('')
  const [name, setName] = useState('')
  const [number, setNumber] = useState('')
  const [error, setError] = useState('')

  const choose = (phone: Found) => {
    setChosen(phone.phone)
    setName(phone.registered ?? phone.phone)
  }

  const search = useCallback(async () => {
    setStep('searching')
    setError('')
    try {
      const found = await api.findPhones()
      setPhones(found)
      const first = found.find((phone) => !phone.registered) ?? found[0]
      if (first) choose(first)
    } catch (reason) {
      setPhones([])
      setError(String(reason))
    }
    setStep('choosing')
  }, [])

  useEffect(() => {
    void search()
    const stop = listen<string>('confirm-number', (event) => setNumber(event.payload))
    return () => void stop.then((end) => end())
  }, [search])

  const register = async (event: FormEvent) => {
    event.preventDefault()
    setNumber('')
    setError('')
    setStep('waiting')
    try {
      await api.register(chosen, name)
      setStep('done')
    } catch (reason) {
      setError(String(reason))
      setStep('choosing')
    }
  }

  // 다시 등록하는 휴대폰은 쓰던 그림을, 새 휴대폰은 아직 아무도 쓰지 않는 첫 그림을 갖는다. PC에 저장할 때와 같은 규칙이다.
  const registered = phones.find((phone) => phone.phone === chosen)?.registered
  const [free] = useState(() => {
    const used = devices.map((device) => device.picture)
    return Array.from({ length: used.length + 1 }, (_, number) => number).find((number) => !used.includes(number))
  })
  const picture = devices.find((device) => device.name === registered)?.picture ?? free
  const shown = number && `${number.slice(0, 3)} ${number.slice(3)}`
  const found = step !== 'searching' && phones.length > 0

  return (
    <Page title="휴대폰 등록" onClose={onClose}>
      <Split
        phone={<Phone picture={found ? picture : undefined} busy={step === 'searching'} number={step === 'waiting' ? shown : ''} />}
        note={found && <p>{step === 'done' ? name.trim() : '이 그림으로 선반에 놓입니다'}</p>}
      >
        {step === 'searching' && (
          <>
            <div className="body">
              <h1>휴대폰을 찾고 있습니다</h1>
              <p className="wait" role="status">
                <span className="spinner" /> 휴대폰에서 슈웅 앱을 열어 두세요
              </p>
            </div>
            <footer>
              <Button onClick={onClose}>취소</Button>
            </footer>
          </>
        )}
        {step === 'choosing' && phones.length === 0 && (
          <>
            <div className="body">
              <h1>휴대폰을 찾지 못했습니다</h1>
              {error ? <Notice>{error}</Notice> : <p>휴대폰에서 아래를 확인해 주세요</p>}
              <ol>
                <li>PC와 같은 계정으로 Tailscale이 연결돼 있습니다</li>
                <li>설정의 개발자 옵션에서 무선 디버깅이 켜져 있고, 이 PC와 페어링한 적이 있습니다</li>
                <li>슈웅 앱 화면이 열려 있습니다</li>
              </ol>
            </div>
            <footer>
              <Button onClick={onClose}>취소</Button>
              <Button kind="primary" onClick={search}>
                다시 찾기
              </Button>
            </footer>
          </>
        )}
        {step === 'choosing' && phones.length > 0 && (
          <form onSubmit={register}>
            <div className="body">
              <h1>어느 휴대폰을 등록할까요?</h1>
              <fieldset className="found">
                <legend className="unseen">찾은 휴대폰</legend>
                {phones.map((phone) => (
                  <label key={phone.phone}>
                    <input type="radio" name="phone" checked={chosen === phone.phone} onChange={() => choose(phone)} />
                    <span>
                      {phone.phone}
                      {phone.registered && <small>등록됨: {phone.registered}</small>}
                    </span>
                  </label>
                ))}
              </fieldset>
              <label className="name">
                <span>이름</span>
                <input value={name} maxLength={40} required onChange={(event) => setName(event.target.value)} />
              </label>
              <p className="hint">알아보기 쉬운 이름으로 바꿔도 됩니다</p>
            </div>
            <footer>
              {error && <Notice>{error}</Notice>}
              <Button kind="link" onClick={search}>
                다시 찾기
              </Button>
              <Button onClick={onClose}>취소</Button>
              <Button kind="primary" submit>
                등록
              </Button>
            </footer>
          </form>
        )}
        {step === 'waiting' && (
          <>
            <div className="body">
              <h1>휴대폰에 같은 번호가 보이나요?</h1>
              <p className="number" aria-live="polite">
                {shown || <span className="spinner" />}
              </p>
              <p>번호가 같으면 휴대폰에서 허용을 눌러 주세요</p>
              <p className="hint">번호가 다르거나 그만두려면 휴대폰에서 거절을 눌러 주세요</p>
              <p className="wait" role="status">
                <span className="spinner" /> 휴대폰의 응답을 기다리는 중
              </p>
            </div>
            <footer>
              <Button onClick={onClose}>닫기</Button>
            </footer>
          </>
        )}
        {step === 'done' && (
          <>
            <div className="body">
              <h1 role="status">{name.trim()} 등록을 마쳤습니다</h1>
              <p>이제 이 PC에서 휴대폰 화면을 열 수 있습니다</p>
            </div>
            <footer>
              <Button kind="primary" onClick={onClose}>
                확인
              </Button>
            </footer>
          </>
        )}
      </Split>
    </Page>
  )
}
