import { type ReactNode, useId, useLayoutEffect, useRef, useState } from 'react'
import { paint } from './art'

const PATHS = {
  gear: 'M4 7h8m5 0h3M4 17h3m5 0h8M14.5 9.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5ZM9.5 19.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z',
  check: 'm5 12.5 4.5 4.5L19 7.5',
  warn: 'M12 8v5m0 3.5v.01M12 3 2.5 20h19Z',
}

export function Icon({ name }: { name: keyof typeof PATHS }) {
  return (
    <svg className="icon" viewBox="0 0 24 24" aria-hidden="true">
      <path d={PATHS[name]} />
    </svg>
  )
}

type PhoneProps = {
  /** 기기의 그림 번호. 없으면 아직 휴대폰이 없는 빈자리를 그린다. */
  picture?: number
  /** off: 연결할 수 없음, window: PC 창이 나와 있음 */
  look?: 'on' | 'off' | 'window'
  /** PC 창의 제목 */
  name?: string
  /** 휴대폰 화면에 띄울 확인 번호 */
  number?: string
  busy?: boolean
}

/** 선반에 선 휴대폰. 상태가 그림으로 보이고, 읽을 내용은 옆의 글이 맡는다. */
export function Phone({ picture, look = 'on', name = '', number, busy }: PhoneProps) {
  const id = useId().replace(/\W/g, '')
  const angular = (picture ?? 0) % 2 === 0
  const title = name.length > 13 ? `${name.slice(0, 12)}…` : name
  return (
    <svg className={`phone ${look} ${busy ? 'busy' : ''}`} viewBox="-44 -36 200 276" preserveAspectRatio="xMidYMax meet" aria-hidden="true">
      <defs>
        <clipPath id={`${id}screen`}>
          <rect x="6" y="6" width="100" height="220" rx={angular ? 9 : 19} />
        </clipPath>
        <clipPath id={`${id}window`}>
          <rect x="-23" y="43" width="157" height="146" rx="7" />
        </clipPath>
        <linearGradient id={`${id}metal`}>
          <stop stopColor="#a7adb3" />
          <stop offset=".12" stopColor="#3c4146" />
          <stop offset=".9" stopColor="#23272b" />
          <stop offset="1" stopColor="#7c8389" />
        </linearGradient>
        <radialGradient id={`${id}shadow`}>
          <stop stopColor="#281400" stopOpacity=".5" />
          <stop offset="1" stopColor="#281400" stopOpacity="0" />
        </radialGradient>
      </defs>
      <ellipse cx="60" cy="231" rx="76" ry="8" fill={`url(#${id}shadow)`} />
      {picture === undefined ? (
        <rect className="slot" x="2" y="2" width="108" height="228" rx="14" />
      ) : (
        <>
          <rect x="110" y="62" width="2" height="30" rx="1" fill="#555c62" />
          <rect width="111" height="232" rx={angular ? 12 : 23} fill={`url(#${id}metal)`} />
          <rect x="3" y="3" width="105" height="226" rx={angular ? 10 : 21} fill="#0b0d0f" />
          <g clipPath={`url(#${id}screen)`}>
            <g
              className="screen"
              transform="translate(6 6) scale(1 1.048)"
              dangerouslySetInnerHTML={{ __html: paint(picture, `${id}sky`) }}
            />
            {look === 'on' && <path d="M6 6h62L20 226H6z" fill="#fff" opacity=".1" />}
            {number && (
              <>
                <rect x="11" y="86" width="90" height="50" rx="10" fill="#fff" />
                <text x="56" y="117" textAnchor="middle" fontSize="18" fontWeight="800" fill="#14251f">
                  {number}
                </text>
              </>
            )}
          </g>
          {angular ? (
            <circle cx="56" cy="16" r="3.5" fill="#0b0d0f" />
          ) : (
            <path d="M44 5h24q-3 1-4 5-2 7-8 7t-8-7q-1-4-4-5z" fill="#0b0d0f" />
          )}
          {look === 'window' && (
            <g className="window">
              <rect x="-25" y="49" width="161" height="146" rx="9" fill="#000" opacity=".22" />
              <g clipPath={`url(#${id}window)`}>
                <rect x="-23" y="43" width="157" height="146" fill="#fdfdfd" />
                <text x="-16" y="55" fontSize="10" fontWeight="650" fill="#222">
                  {title}
                </text>
                <svg x="-23" y="60" width="157" height="129" viewBox="0 62 100 82.2" preserveAspectRatio="xMidYMid slice">
                  <g dangerouslySetInnerHTML={{ __html: paint(picture, `${id}view`) }} />
                </svg>
              </g>
            </g>
          )}
        </>
      )}
    </svg>
  )
}

type ButtonProps = {
  children: ReactNode
  onClick?: () => unknown
  kind?: 'primary' | 'plain' | 'danger' | 'round' | 'link'
  busy?: boolean
  disabled?: boolean
  submit?: boolean
  label?: string
  expanded?: boolean
}

/** 누른 일이 끝날 때까지 돌아가는 표시를 보이고 다시 누르지 못하게 한다. */
export function Button({ children, onClick, kind = 'plain', busy = false, disabled, submit, label, expanded }: ButtonProps) {
  const [working, setWorking] = useState(false)
  const waiting = busy || working
  const click = async () => {
    setWorking(true)
    try {
      await onClick?.()
    } finally {
      setWorking(false)
    }
  }
  return (
    <button
      type={submit ? 'submit' : 'button'}
      className={`button ${kind}`}
      disabled={disabled || waiting}
      aria-busy={waiting}
      aria-label={label}
      aria-expanded={expanded}
      title={label}
      onClick={submit ? undefined : click}
    >
      {waiting && <span className="spinner" />}
      {waiting && label ? null : children}
    </button>
  )
}

/** 왼쪽은 휴대폰이 선 선반, 오른쪽은 읽고 고르는 종이. `note`는 선반에 적는 글이다. */
export function Split({ phone, note, children }: { phone: ReactNode; note?: ReactNode; children: ReactNode }) {
  return (
    <div className="split">
      <div className="side">
        <div className="stand">{phone}</div>
        <div className="ground">{note}</div>
      </div>
      <div className="paper">{children}</div>
    </div>
  )
}

/** 창 전체를 덮는 화면. 열려 있는 동안만 그리고 Esc로 닫는다. */
export function Page({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const dialog = useRef<HTMLDialogElement>(null)
  // 화면에서 사라지기 전에 닫아야 브라우저가 초점을 눌렀던 단추로 돌려준다.
  useLayoutEffect(() => {
    const element = dialog.current
    element?.showModal()
    return () => element?.close()
  }, [])
  return (
    <dialog
      ref={dialog}
      aria-label={title}
      onCancel={(event) => {
        event.preventDefault()
        onClose()
      }}
    >
      {children}
    </dialog>
  )
}

export function Notice({ children }: { children: ReactNode }) {
  return (
    <p className="notice" role="alert">
      <Icon name="warn" />
      <span>{children}</span>
    </p>
  )
}
