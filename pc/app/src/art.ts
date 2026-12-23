/**
 * 기기마다 하나씩 갖는 그림. 화면의 휴대폰, PC 창과 작업표시줄 아이콘이 모두 여기서 나온다.
 * 순서가 기기에 저장된 번호이므로 바꾸거나 중간에 끼워 넣지 않는다. 그림을 고치면 `pnpm icons`로 아이콘을 다시 만든다.
 */
type Picture = { sky: [string, string]; shapes: string; wall: string }

export const PICTURES: Picture[] = [
  {
    // 해
    sky: ['#ffd58a', '#ff8a5b'],
    wall: '#2a7a66',
    shapes:
      '<circle cx="50" cy="104" r="29" fill="#fff4cf"/><path d="M0 128q26-22 54-6t46-8v96H0z" fill="#e4502f"/><path d="M0 150q30-20 58 0t42-6v66H0z" fill="#a62a24"/>',
  },
  {
    // 물결
    sky: ['#e2f8f4', '#6fd0dc'],
    wall: '#f2c14e',
    shapes:
      '<path d="M0 92q12.5-16 25 0t25 0 25 0 25 0v118H0z" fill="#25a5bf"/><path d="M0 116q12.5-16 25 0t25 0 25 0 25 0v94H0z" fill="#0f7299"/><path d="M0 141q12.5-16 25 0t25 0 25 0 25 0v69H0z" fill="#0a4870"/>',
  },
  {
    // 달
    sky: ['#2c2168', '#8a6ae0'],
    wall: '#e9708a',
    shapes:
      '<path d="M62 70a30 30 0 1 0 16 45a25 25 0 0 1-16-45z" fill="#ffe59a"/><circle cx="82" cy="74" r="3" fill="#fff"/><circle cx="20" cy="66" r="2.5" fill="#fff"/><path d="M0 152l30-26 24 22 18-14 28 24v52H0z" fill="#1d1448"/>',
  },
  {
    // 눈 덮인 산
    sky: ['#d9efe0', '#8fcfb4'],
    wall: '#ef8a4a',
    shapes:
      '<path d="M50 70L104 160V210H-4V160z" fill="#2f6f5e"/><path d="M50 70l19 32-11-5-8 10-8-10-11 5z" fill="#fff"/><path d="M0 146l26-22 30 30 18-14 26 22v48H0z" fill="#17453b"/>',
  },
  {
    // 꽃
    sky: ['#ffe3ea', '#f7a6ba'],
    wall: '#4a6fc4',
    shapes:
      '<path d="M50 104V210" stroke="#2f7d4f" stroke-width="7"/><path d="M50 168q-32-2-36-30 32 0 36 30zM50 186q30-2 34-28-30 0-34 28z" fill="#3f9a63"/><g fill="#d1345b"><circle cx="50" cy="80" r="14"/><circle cx="72" cy="96" r="14"/><circle cx="64" cy="121" r="14"/><circle cx="36" cy="121" r="14"/><circle cx="28" cy="96" r="14"/></g><circle cx="50" cy="103" r="13" fill="#ffd34e"/>',
  },
  {
    // 선인장
    sky: ['#fff0b8', '#fbcf5d'],
    wall: '#7a56a8',
    shapes:
      '<circle cx="78" cy="72" r="11" fill="#f0792e"/><path d="M0 158q50-14 100 0v52H0z" fill="#d9813a"/><path d="M50 84v82M26 106v14q0 12 24 12M74 98v16q0 12-24 12" fill="none" stroke="#1f7a55" stroke-width="15" stroke-linecap="round"/>',
  },
  {
    // 고리 행성
    sky: ['#0f2a4a', '#1f5f8c'],
    wall: '#c9cf4a',
    shapes:
      '<circle cx="50" cy="106" r="27" fill="#ff9f6b"/><path d="M25 96q25 12 50 0M24 114q26 12 52 0" fill="none" stroke="#e2703f" stroke-width="5"/><ellipse cx="50" cy="106" rx="43" ry="10" transform="rotate(-20 50 106)" fill="none" stroke="#ffe7b8" stroke-width="5"/><path d="M23.5 100a27 27 0 0 1 53-6z" fill="#ff9f6b"/><g fill="#fff"><circle cx="18" cy="68" r="2.5"/><circle cx="80" cy="150" r="3"/><circle cx="24" cy="152" r="2"/></g>',
  },
  {
    // 무지개
    sky: ['#cfeaff', '#8cc6f5'],
    wall: '#c94f3d',
    shapes:
      '<g fill="none" stroke-width="9"><path d="M12 140a38 38 0 0 1 76 0" stroke="#e8483f"/><path d="M21 140a29 29 0 0 1 58 0" stroke="#ffc53a"/><path d="M30 140a20 20 0 0 1 40 0" stroke="#2f9e6e"/></g><g fill="#fff"><circle cx="18" cy="142" r="13"/><circle cx="34" cy="146" r="11"/><circle cx="68" cy="146" r="11"/><circle cx="84" cy="142" r="13"/></g><path d="M0 172q50-20 100 0v38H0z" fill="#3b8f5b"/>',
  },
]

export const picture = (number: number) => PICTURES[number % PICTURES.length]

/** 100x210 크기의 그림. `id`는 문서 안에서 겹치지 않아야 한다. */
export function paint(number: number, id: string) {
  const { sky, shapes } = picture(number)
  return `<defs><linearGradient id="${id}" x2="0" y2="1"><stop stop-color="${sky[0]}"/><stop offset="1" stop-color="${sky[1]}"/></linearGradient></defs><rect width="100" height="210" fill="url(#${id})"/>${shapes}`
}

const icon = (wall: string, inside: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="1024" height="1024"><defs><clipPath id="shape"><rect width="100" height="100" rx="22"/></clipPath></defs><g clip-path="url(#shape)"><rect width="100" height="100" fill="${wall}"/>${inside}<rect y="86" width="100" height="14" fill="#d79f62"/></g></svg>`

/** 선반에 선 휴대폰. 작업표시줄과 바로가기에 쓴다. */
export const deviceIcon = (number: number) =>
  icon(
    picture(number).wall,
    `<rect x="27" y="10" width="46" height="92" rx="9" fill="#0b0d0f"/><svg x="31" y="14" width="38" height="84" viewBox="12 52 76 130" preserveAspectRatio="xMidYMid slice">${paint(number, 'sky')}</svg>`,
  )

/** 휴대폰에서 PC 창이 나오는 앱 아이콘. */
export const appIcon = () =>
  icon(
    '#1c5a4b',
    '<rect x="16" y="24" width="32" height="70" rx="7" fill="#0b0d0f"/><rect x="19.5" y="27.5" width="25" height="66" rx="4" fill="#ffb25b"/><rect x="38" y="36" width="48" height="36" rx="5" fill="#fff"/><rect x="42" y="44" width="40" height="24" rx="2" fill="#ff7d4d"/>',
  )
