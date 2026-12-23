import { listen } from '@tauri-apps/api/event'
import { type FormEvent, useCallback, useEffect, useState } from 'react'
import { type Phone, api } from './api'
import { Button, Modal, Notice } from './ui'

type Step = 'searching' | 'choosing' | 'waiting' | 'done'

/** 슈웅 앱이 열린 휴대폰을 찾아 등록한다. 주소와 코드는 입력받지 않는다. */
export function Register({ onClose }: { onClose: () => void }) {
  const [step, setStep] = useState<Step>('searching')
  const [phones, setPhones] = useState<Phone[]>([])
  const [chosen, setChosen] = useState('')
  const [name, setName] = useState('')
  const [number, setNumber] = useState('')
  const [error, setError] = useState('')

  const choose = (phone: Phone) => {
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

  return (
    <Modal title="휴대폰 등록" onClose={onClose}>
      {step === 'searching' && (
        <div className="body">
          <p className="wait" role="status">
            <span className="spinner" /> 슈웅 앱이 열린 휴대폰을 찾는 중
          </p>
        </div>
      )}
      {step === 'choosing' && phones.length === 0 && (
        <>
          <div className="body">
            {error ? <Notice>{error}</Notice> : <p>휴대폰을 찾지 못했습니다. 휴대폰에서 아래를 확인해 주세요</p>}
            <ol>
              <li>PC와 같은 계정으로 Tailscale이 연결돼 있습니다</li>
              <li>설정의 개발자 옵션에서 무선 디버깅이 켜져 있고, 이 PC와 페어링한 적이 있습니다</li>
              <li>슈웅 앱 화면이 열려 있습니다</li>
            </ol>
          </div>
          <footer>
            <Button kind="primary" onClick={search}>
              다시 찾기
            </Button>
          </footer>
        </>
      )}
      {step === 'choosing' && phones.length > 0 && (
        <form onSubmit={register}>
          <div className="body">
            {error && <Notice>{error}</Notice>}
            <fieldset>
              <legend>찾은 휴대폰</legend>
              {phones.map((phone) => (
                <label className="choice" key={phone.phone}>
                  <input
                    type="radio"
                    name="phone"
                    checked={chosen === phone.phone}
                    onChange={() => choose(phone)}
                  />
                  <span>{phone.phone}</span>
                  {phone.registered && <span className="model">등록됨: {phone.registered}</span>}
                </label>
              ))}
            </fieldset>
            <label className="field">
              <span>이름</span>
              <input value={name} maxLength={40} required onChange={(event) => setName(event.target.value)} />
            </label>
          </div>
          <footer>
            <Button onClick={search}>다시 찾기</Button>
            <Button kind="primary" submit>
              등록
            </Button>
          </footer>
        </form>
      )}
      {step === 'waiting' && (
        <div className="body">
          <p>휴대폰 화면의 확인 번호가 아래와 같으면 휴대폰에서 허용을 눌러 주세요</p>
          <p className="number" aria-live="polite">
            {number ? `${number.slice(0, 3)} ${number.slice(3)}` : <span className="spinner large" />}
          </p>
          <p className="wait" role="status">
            <span className="spinner" /> 휴대폰의 응답을 기다리는 중
          </p>
          <p className="hint">번호가 다르거나 그만두려면 휴대폰에서 거절을 눌러 주세요</p>
        </div>
      )}
      {step === 'done' && (
        <>
          <div className="body">
            <p role="status">{name.trim()} 등록을 마쳤습니다</p>
          </div>
          <footer>
            <Button kind="primary" onClick={onClose}>
              확인
            </Button>
          </footer>
        </>
      )}
    </Modal>
  )
}
