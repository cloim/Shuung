import { invoke } from '@tauri-apps/api/core'

export type Options = {
  max_size: number | null
  video_mbps: number
  max_fps: number | null
  audio: boolean
  physical_keyboard: boolean
  turn_screen_off: boolean
  screen_timeout_minutes: number | null
  power_off_on_close: boolean
  extra: string
}

/** 이 PC의 에이전트에 허용한 일 */
export type Access = 'off' | 'read' | 'control'

export type Health = { state: 'unknown' | 'checking' | 'ready' } | { state: 'problem'; reason: string }

export type Device = {
  id: string
  name: string
  model: string
  /** 기기를 등록할 때 정해져 바뀌지 않는 그림 번호 */
  picture: number
  options: Options
  agent: Access
  phase: 'starting' | 'running' | 'closing' | null
  health: Health
}

export type Check = {
  item: 'tailscale' | 'scrcpy' | 'adb'
  state: 'ready' | 'missing' | 'outdated' | 'off' | 'failed'
  detail: string
}

export type Phone = { phone: string; registered: string | null }

export const api = {
  environment: () => invoke<Check[]>('environment'),
  chooseScrcpy: () => invoke<boolean>('choose_scrcpy'),
  openPage: (item: Check['item']) => invoke<void>('open_page', { item }),
  devices: () => invoke<Device[]>('devices'),
  checkDevices: () => invoke<void>('check_devices'),
  findPhones: () => invoke<Phone[]>('find_phones'),
  register: (phone: string, name: string) => invoke<void>('register', { phone, name }),
  start: (id: string) => invoke<void>('start_mirror', { id }),
  stop: (id: string) => invoke<void>('stop_mirror', { id }),
  save: (id: string, name: string, options: Options, agent: Access) =>
    invoke<void>('save_device', { id, name, options, agent }),
  remove: (id: string) => invoke<void>('remove_device', { id }),
  createShortcut: (id: string) => invoke<string>('create_shortcut', { id }),
}
