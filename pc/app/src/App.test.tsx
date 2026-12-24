import { emit } from '@tauri-apps/api/event'
import { mockIPC } from '@tauri-apps/api/mocks'
import { act, cleanup, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { App } from './App'
import type { Check, Device, Options, Phone } from './api'

const OPTIONS: Options = {
  max_size: 1024,
  video_mbps: 2,
  max_fps: 45,
  audio: false,
  physical_keyboard: true,
  turn_screen_off: true,
  screen_timeout_minutes: 30,
  power_off_on_close: true,
  extra: '',
}

const device = (name: string, change: Partial<Device> = {}): Device => ({
  id: name,
  name,
  model: 'SM-TEST',
  picture: 0,
  options: OPTIONS,
  agent: 'off',
  phase: null,
  health: { state: 'ready' },
  ...change,
})

const allReady: Check[] = [
  { item: 'tailscale', state: 'ready', detail: '연결됨' },
  { item: 'scrcpy', state: 'ready', detail: '5.1' },
  { item: 'adb', state: 'ready', detail: '37.0.4' },
]

let checks: Check[]
let devices: Device[]
let phones: Phone[]
let calls: [string, unknown][]
let answer: Record<string, () => unknown>

beforeEach(() => {
  checks = allReady
  devices = []
  phones = []
  calls = []
  answer = {}
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '')
  }
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open')
  }
  mockIPC(
    (command, args) => {
      calls.push([command, args])
      if (command in answer) return answer[command]()
      if (command === 'environment') return checks
      if (command === 'devices') return devices
      if (command === 'find_phones') return phones
      return undefined
    },
    { shouldMockEvents: true },
  )
})

afterEach(cleanup)

const called = (command: string) => calls.filter(([name]) => name === command).map(([, args]) => args)

test('기기마다 상태와 할 일을 따로 보인다', async () => {
  devices = [
    device('집폰', { phase: 'running' }),
    device('시험폰', { health: { state: 'problem', reason: '휴대폰이 Wi-Fi에 연결돼 있지 않습니다' } }),
    device('새폰'),
  ]
  render(<App />)
  const home = within(await screen.findByRole('listitem', { name: '집폰' }))
  expect(home.getByText('PC에서 보는 중')).toBeTruthy()
  const failed = within(screen.getByRole('listitem', { name: '시험폰' }))
  expect(failed.getByRole('status').textContent).toContain('Wi-Fi')
  expect(failed.queryByRole('button', { name: '화면 열기' })).toBeNull()
  const before = called('check_devices').length
  await userEvent.click(failed.getByRole('button', { name: '다시 확인' }))
  expect(called('check_devices').length).toBe(before + 1)

  await userEvent.click(within(screen.getByRole('listitem', { name: '새폰' })).getByRole('button', { name: '화면 열기' }))
  await userEvent.click(home.getByRole('button', { name: '닫기' }))
  expect(called('start_mirror')).toEqual([{ id: '새폰' }])
  expect(called('stop_mirror')).toEqual([{ id: '집폰' }])
})

test('기기 상태가 바뀌면 화면도 바뀐다', async () => {
  devices = [device('집폰')]
  render(<App />)
  await screen.findByText('열 수 있습니다')
  devices = [device('집폰', { phase: 'starting' })]
  await act(() => emit('changed'))
  expect(await screen.findByText('화면을 여는 중')).toBeTruthy()
  expect(screen.queryByRole('button', { name: '화면 열기' })).toBeNull()
})

test('빠진 준비물이 있으면 목록 대신 해결 방법을 보인다', async () => {
  checks = [
    { item: 'tailscale', state: 'off', detail: '' },
    { item: 'scrcpy', state: 'missing', detail: '' },
    { item: 'adb', state: 'missing', detail: '' },
  ]
  devices = [device('집폰')]
  render(<App />)
  await screen.findByRole('heading', { name: 'PC에 필요한 것을 준비해 주세요' })
  expect(screen.queryByText('집폰')).toBeNull()
  expect(called('check_devices')).toEqual([])
  expect((screen.getByRole('button', { name: '시작하기' }) as HTMLButtonElement).disabled).toBe(true)

  answer.choose_scrcpy = () => {
    checks = allReady
    return true
  }
  await userEvent.click(screen.getByRole('button', { name: 'scrcpy.exe 고르기' }))
  expect(await screen.findByText('집폰')).toBeTruthy()
  await waitFor(() => expect(called('check_devices').length).toBe(1))
})

test('찾은 휴대폰을 확인 번호로 등록한다', async () => {
  phones = [
    { phone: 'old-phone', registered: '집폰' },
    { phone: 'new-phone', registered: null },
  ]
  let allow = () => {}
  answer.register = () => new Promise<void>((resolve) => (allow = resolve))
  render(<App />)
  await userEvent.click(await screen.findByRole('button', { name: '휴대폰 등록' }))
  const name = (await screen.findByLabelText('이름')) as HTMLInputElement
  expect(name.value).toBe('new-phone')
  await userEvent.clear(name)
  await userEvent.type(name, '새폰')
  await userEvent.click(screen.getByRole('button', { name: '등록' }))
  expect(called('register')).toEqual([{ phone: 'new-phone', name: '새폰' }])
  await act(() => emit('confirm-number', '048525'))
  expect(await screen.findByText('048 525', { selector: 'p' })).toBeTruthy()
  await act(async () => allow())
  expect(await screen.findByText('새폰 등록을 마쳤습니다')).toBeTruthy()
})

test('등록하지 못하면 이유를 보이고 다시 할 수 있다', async () => {
  phones = [{ phone: 'new-phone', registered: null }]
  answer.register = () => Promise.reject('휴대폰에서 등록을 거절했거나 슈웅 화면을 닫았습니다')
  render(<App />)
  await userEvent.click(await screen.findByRole('button', { name: '휴대폰 등록' }))
  await userEvent.click(await screen.findByRole('button', { name: '등록' }))
  expect((await screen.findByRole('alert')).textContent).toContain('거절')
  expect(screen.getByRole('button', { name: '등록' })).toBeTruthy()
})

test('설정은 그 기기에만 저장하고 잘못된 옵션은 이유를 보인다', async () => {
  devices = [device('집폰'), device('시험폰')]
  render(<App />)
  await userEvent.click(await screen.findByRole('button', { name: '집폰 설정' }))
  await userEvent.click(screen.getByRole('radio', { name: '선명하게' }))
  await userEvent.click(screen.getByRole('switch', { name: '휴대폰 소리를 PC로 듣기' }))
  answer.save_device = () => Promise.reject('추가 옵션을 확인해 주세요')
  await userEvent.click(screen.getByRole('button', { name: '저장' }))
  expect((await screen.findByRole('alert')).textContent).toContain('추가 옵션')

  answer.save_device = () => undefined
  await userEvent.click(screen.getByRole('button', { name: '저장' }))
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  expect(called('save_device')[1]).toEqual({ id: '집폰', name: '집폰', options: { ...OPTIONS, max_size: 1600, audio: true }, agent: 'off' })
})

test('선택지에 없는 값이 저장돼 있어도 이름만 바꾸면 그대로 둔다', async () => {
  const options = { ...OPTIONS, max_size: 1280, video_mbps: 3, max_fps: 24, screen_timeout_minutes: 45, extra: '--always-on-top' }
  devices = [device('집폰', { options, agent: 'read' })]
  render(<App />)
  await userEvent.click(await screen.findByRole('button', { name: '집폰 설정' }))
  expect((screen.getByRole('radio', { name: '직접 정한 값 (3)' }) as HTMLInputElement).checked).toBe(true)
  await userEvent.click(screen.getByRole('radio', { name: '많이' }))
  await userEvent.click(screen.getByRole('radio', { name: '직접 정한 값 (3)' }))
  await userEvent.type(screen.getByLabelText('이름'), ' 2')
  await userEvent.click(screen.getByRole('button', { name: '저장' }))
  expect(called('save_device')).toEqual([{ id: '집폰', name: '집폰 2', options, agent: 'read' }])
})

test('에이전트에 허용할 일을 고르고, 무엇을 할 수 있는지 알려 준다', async () => {
  devices = [device('집폰')]
  render(<App />)
  await userEvent.click(await screen.findByRole('button', { name: '집폰 설정' }))
  expect((screen.getByRole('radio', { name: '안 함' }) as HTMLInputElement).checked).toBe(true)
  expect(screen.queryByText(/알림에 답장/)).toBeNull()
  await userEvent.click(screen.getByRole('radio', { name: '보고 조작' }))
  expect(screen.getByText(/알림에 답장/)).toBeTruthy()
  await userEvent.click(screen.getByRole('button', { name: '저장' }))
  expect(called('save_device')).toEqual([{ id: '집폰', name: '집폰', options: OPTIONS, agent: 'control' }])
})

test('등록 삭제는 한 번 더 묻고, 열려 있으면 막는다', async () => {
  devices = [device('집폰'), device('시험폰', { phase: 'running' })]
  render(<App />)
  await userEvent.click(await screen.findByRole('button', { name: '시험폰 설정' }))
  expect(screen.queryByRole('button', { name: '등록 삭제' })).toBeNull()
  await userEvent.click(screen.getByRole('button', { name: '취소' }))

  await userEvent.click(screen.getByRole('button', { name: '집폰 설정' }))
  await userEvent.click(screen.getByRole('button', { name: '등록 삭제' }))
  expect(called('remove_device')).toEqual([])
  await userEvent.click(screen.getByRole('button', { name: '삭제' }))
  expect(called('remove_device')).toEqual([{ id: '집폰' }])
})

test('창을 다시 봐도 방금 확인했으면 휴대폰에 또 묻지 않는다', async () => {
  devices = [device('집폰')]
  render(<App />)
  await waitFor(() => expect(called('check_devices').length).toBe(1))
  await act(async () => void window.dispatchEvent(new Event('focus')))
  expect(called('check_devices').length).toBe(1)
  vi.spyOn(Date, 'now').mockReturnValue(Date.now() + 60_000)
  await act(async () => void window.dispatchEvent(new Event('focus')))
  expect(called('check_devices').length).toBe(2)
  vi.restoreAllMocks()
})
