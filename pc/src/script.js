// 스크립트에서 쓰는 함수. 이름과 인자는 phone_ 도구와 맞춘다.
(function (global) {
  'use strict'
  const call = global.__call
  delete global.__call
  const parse = JSON.parse
  const stringify = JSON.stringify

  function step(tool, args) {
    const result = parse(call(tool, stringify(args === undefined ? {} : args)))
    if (!result.error_code) return result
    const error = new Error(result.error_code + ': ' + (result.hint || ''))
    error.code = result.error_code
    error.call = tool
    error.outcome = result.outcome
    error.hint = result.hint
    error.result = result
    throw error
  }
  function invalid(hint) {
    const error = new Error('invalid_args: ' + hint)
    error.code = 'invalid_args'
    error.outcome = 'not_sent'
    error.hint = hint
    throw error
  }
  const isObject = (value) => value !== null && typeof value === 'object' && !Array.isArray(value)
  const options = (value, name) => {
    if (value === undefined) return {}
    if (!isObject(value)) invalid(name + '의 옵션은 객체로 적어 주세요')
    return value
  }
  const selector = (value) => (typeof value === 'string' ? { text: value } : isObject(value) ? value : invalid('선택자는 글이나 객체로 적어 주세요'))

  global.status = () => step('phone_status')
  global.read = (opts) => {
    const args = Object.assign({ format: 'json' }, options(opts, 'read'))
    return step('phone_get_tree', args).screen
  }
  global.find = (sel, opts) => {
    const { within, index, editable, clickable, max, settle } = options(opts, 'find')
    const target = Object.assign({}, selector(sel))
    for (const [key, value] of Object.entries({ within, index, editable, clickable })) if (value !== undefined) target[key] = value
    const args = { target }
    if (max !== undefined) args.max = max
    if (settle !== undefined) args.settle = settle
    return step('find', args)
  }
  global.readField = (sel, opts) => {
    const { take, regex, flags, index } = options(opts, 'readField')
    if (take !== undefined && !['text', 'desc', 'hint', 'res_id', 'class'].includes(take)) invalid('take가 올바르지 않습니다')
    const found = global.find(sel).matches[index || 0]
    if (!found) {
      const error = new Error('no_match: 화면에 맞는 요소가 없습니다')
      error.code = 'no_match'
      throw error
    }
    const value = take ? found[take] : found.text || found.desc
    if (regex === undefined) return value
    const match = new RegExp(regex, flags || '').exec(value)
    return match ? (match[1] !== undefined ? match[1] : match[0]) : null
  }
  global.click = (target, opts) => {
    const where = typeof target === 'number' ? { node_id: target } : selector(target)
    return step('phone_click', Object.assign({}, where, options(opts, 'click')))
  }
  global.type = (text, opts) =>
    step('phone_type', Object.assign({}, isObject(text) ? text : { text: String(text) }, options(opts, 'type')))
  global.scroll = (direction, opts) =>
    step('phone_scroll', Object.assign({}, isObject(direction) ? direction : direction === undefined ? {} : { direction }, options(opts, 'scroll')))
  global.drag = (opts) => step('phone_drag', options(opts, 'drag'))
  global.pinch = (scale, opts) => step('phone_pinch', Object.assign({}, isObject(scale) ? scale : { scale }, options(opts, 'pinch')))
  global.key = (key, opts) => step('phone_key', Object.assign({ key }, options(opts, 'key')))
  global.wait = (condition, opts) => {
    const args = Object.assign({ return_tree: false }, condition === undefined ? {} : selector(condition), options(opts, 'wait'))
    const result = step('phone_wait', args)
    if (result.matched) return result
    const error = new Error('wait_timeout: 기다리던 화면이 나타나지 않았습니다')
    error.code = 'wait_timeout'
    error.call = 'phone_wait'
    error.result = result
    throw error
  }
  global.globalAction = (action, opts) => step('phone_global_action', Object.assign({ action }, options(opts, 'globalAction')))
  global.openApp = (app, opts) => step('phone_open_app', Object.assign({ app }, options(opts, 'openApp')))
  global.openUrl = (url, opts) => step('phone_open_url', Object.assign({ url }, options(opts, 'openUrl')))
  global.apps = (query) => step('phone_list_apps', isObject(query) ? query : query === undefined ? {} : { query }).apps
  global.notifications = (opts) => step('phone_notifications', options(opts, 'notifications')).notifications
  global.replyNotification = (opts) => step('phone_reply_notification', options(opts, 'replyNotification'))
  global.notificationAction = (action_key, opts) => step('phone_notification_action', Object.assign({ action_key }, options(opts, 'notificationAction')))
  global.readList = (opts) => step('phone_read_list', options(opts, 'readList'))
  global.sleep = (ms) => {
    if (!Number.isInteger(ms) || ms < 0 || ms > 5000) invalid('sleep은 0~5000 사이의 정수입니다')
    step('sleep', { ms })
  }
  const line = (value) => (typeof value === 'string' ? value : value instanceof Error ? String(value) : stringify(value))
  global.log = (...values) => void step('log', { line: values.map(line).join(' ') })
  global.console = { log: global.log }
  global.output = (key, value) => void step('output', { key: String(key), value: value === undefined ? null : value })

  const freeze = (value) => {
    if (value !== null && typeof value === 'object') Object.values(value).forEach(freeze)
    return Object.freeze(value)
  }
  global.args = freeze(global.args)
})(globalThis)
