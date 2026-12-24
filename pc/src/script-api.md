# phone_script에서 쓰는 함수

동기 JavaScript입니다. `async`, 네트워크, 파일, 타이머는 없습니다. 맨 바깥의 `return`이 `result`가 됩니다.

| 함수 | 설명 |
|---|---|
| `status()` | `phone_status` |
| `read({format, only_interactive, max_nodes, settle})` | 화면. 기본은 `nodes[].node_id`가 있는 객체 |
| `find(선택자, {within, index, editable, clickable, max, settle})` | `{package, count, matches:[{node_id, text, desc, hint, res_id, class, bounds, clickable, editable, enabled}]}` |
| `readField(선택자, {take, regex, flags, index})` | 글 하나. `regex`가 있으면 첫 묶음. 요소가 없으면 `no_match` |
| `click(글, 번호, 선택자, {x, y}; 옵션)` | `phone_click`. `long_click`, `double_click` |
| `type(글, {target, node_id, append, submit})` | `phone_type`. 선택자는 `target` 안에 |
| `scroll(방향이나 옵션, 옵션)` | `phone_scroll` |
| `drag(옵션)`, `pinch(배율, 옵션)`, `key(이름, {repeat})` | 같은 이름의 도구 |
| `wait(글이나 선택자, {timeout_ms, text_gone, package, exact})` | 시간이 지나면 `wait_timeout`을 던짐 |
| `globalAction(이름)`, `openApp(앱)`, `openUrl(주소, 옵션)`, `apps(검색어)` | 같은 이름의 도구 |
| `notifications(옵션)`, `replyNotification(옵션)`, `notificationAction(열쇠)` | 알림 |
| `readList(옵션)` | `phone_read_list` |
| `sleep(ms)` | 0~5000 |
| `log(...)`, `output(이름, 값)`, `args` | 기록, 중간 결과, 넘겨받은 값 |

- 실패하면 `code`, `outcome`, `hint`, `result`가 있는 오류를 던집니다. `no_match`, `wait_timeout` 같은 것은 `try`로 넘길 수 있습니다.
- 보호 화면, 잠금, 허용 취소, 결과를 알 수 없는 동작은 `try` 안에서도 스크립트를 바로 끝냅니다.
- 되풀이에는 끝나는 조건을 두고, 동작마다 나아갔는지 확인하세요. 다시 실행할 때는 이미 끝난 일을 건너뛰세요.
- 화면을 바꾸지 않는 동작에는 `{return_tree: false}`를 쓰면 빠릅니다. 그림은 스크립트 밖에서만 찍을 수 있습니다.

```js
openApp('설정')
scroll({ until_text: '휴대전화 정보', max_scrolls: 15 })
click('휴대전화 정보')
wait('모델명')
return find({ text_regex: '^SM-' }).matches.map((m) => m.text)
```
