import { type ReactNode, useEffect, useId, useRef, useState } from 'react'

const PATHS = {
  refresh: 'M20 11a8 8 0 1 0-2.3 6.3M20 5v6h-6',
  gear: 'M4 7h8m5 0h3M4 17h3m5 0h8M14.5 9.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5ZM9.5 19.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z',
  check: 'm5 12.5 4.5 4.5L19 7.5',
  warn: 'M12 8v5m0 3.5v.01M12 3 2.5 20h19Z',
  close: 'm6 6 12 12M18 6 6 18',
}

export function Icon({ name }: { name: keyof typeof PATHS }) {
  return (
    <svg className="icon" viewBox="0 0 24 24" aria-hidden="true">
      <path d={PATHS[name]} />
    </svg>
  )
}

/** 휴대폰 창과 작업표시줄에 쓰는 것과 같은 그림. */
export function DeviceIcon({ color }: { color: string }) {
  return (
    <svg className="device-icon" viewBox="0 0 48 48" aria-hidden="true">
      <rect width="48" height="48" rx="12" fill={color} />
      <path d="M38 10 9 22l10 4 4 12z" fill="#fff" />
    </svg>
  )
}

type ButtonProps = {
  children: ReactNode
  onClick?: () => unknown
  kind?: 'primary' | 'plain' | 'danger'
  busy?: boolean
  disabled?: boolean
  submit?: boolean
  label?: string
}

/** 누른 일이 끝날 때까지 돌아가는 표시를 보이고 다시 누르지 못하게 한다. */
export function Button({ children, onClick, kind = 'plain', busy = false, disabled, submit, label }: ButtonProps) {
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
      title={label}
      onClick={submit ? undefined : click}
    >
      {waiting && <span className="spinner" />}
      {waiting && label ? null : children}
    </button>
  )
}

/** 열려 있는 동안만 그린다. Esc나 닫기 단추로 닫는다. */
export function Modal({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const heading = useId()
  useEffect(() => {
    const element = dialog.current
    element?.showModal()
    return () => element?.close()
  }, [])
  return (
    <dialog
      ref={dialog}
      aria-labelledby={heading}
      onCancel={(event) => {
        event.preventDefault()
        onClose()
      }}
    >
      <header>
        <h2 id={heading}>{title}</h2>
        <Button label="닫기" onClick={onClose}>
          <Icon name="close" />
        </Button>
      </header>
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
