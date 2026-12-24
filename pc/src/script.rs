//! 에이전트가 보낸 JavaScript를 실행한다. 네트워크, 파일, 모듈은 쓸 수 없고 휴대폰 동작만 부를 수 있다.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use rquickjs::context::EvalOptions;
use rquickjs::{CatchResultExt, Context, Function, Runtime};
use serde_json::{Map, Value, json};

const PRELUDE: &str = include_str!("script.js");
const MEMORY: usize = 64 * 1024 * 1024;
const STACK: usize = 1024 * 1024;
const MAX_LOGS: usize = 200;
const MAX_OUTPUTS: usize = 100;
const MAX_TEXT: usize = 256 * 1024;

/// 스크립트가 `try`로 넘길 수 있는 실패. 나머지는 바로 끝낸다.
const CATCHABLE: [&str; 23] = [
    "no_match", "ambiguous_selector", "invalid_args", "invalid_regex", "stale_node", "not_editable", "not_scrollable",
    "node_disabled", "no_focused_field", "reached_end", "obscured", "out_of_bounds", "stale_screenshot", "append_unsupported",
    "notification_changed", "notification_gone", "duplicate_suspected", "app_not_found", "ambiguous_app", "launch_failed",
    "clipboard_protected", "input_refused", "unsupported",
];

enum Event {
    Call(String, String),
    Done(Result<String, String>),
}

/// `call`은 휴대폰 동작 하나를 하고 결과를 돌려준다. `cancelled`가 켜지거나 제한 시간이 지나면 멈춘다.
pub(crate) fn run(
    code: &str,
    args: &Value,
    limit: Option<Duration>,
    cancelled: &AtomicBool,
    mut call: impl FnMut(&str, &Value) -> Value,
) -> Value {
    let started = Instant::now();
    let deadline = limit.map(|limit| started + limit);
    let stop = Arc::new(AtomicBool::new(false));
    let (events, inbox) = channel();
    let (answers, replies) = channel();
    let engine = {
        let (code, args, stop) = (code.to_owned(), args.to_string(), stop.clone());
        std::thread::Builder::new().stack_size(4 * STACK).spawn(move || {
            let result = execute(&code, &args, deadline, stop, events.clone(), replies);
            let _ = events.send(Event::Done(result));
        })
    };
    if engine.is_err() {
        return json!({ "ok": false, "outcome": "not_sent", "error_code": "script_failed", "error": "스크립트를 시작하지 못했습니다" });
    }

    let (mut logs, mut outputs) = (Vec::new(), Map::new());
    let (mut calls, mut sent, mut unknown) = (0, 0, false);
    let mut failure: Option<(String, String, Value)> = None;
    let late = |deadline: Option<Instant>| deadline.is_some_and(|deadline| Instant::now() > deadline);
    let finished = loop {
        // 계산만 하는 스크립트도 취소할 수 있게 가끔 깨어난다.
        let event = match inbox.recv_timeout(Duration::from_millis(100)) {
            Ok(event) => event,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if cancelled.load(SeqCst) {
                    stop.store(true, SeqCst);
                }
                continue;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break Err("스크립트가 비정상 종료했습니다".into()),
        };
        let (tool, args) = match event {
            Event::Done(result) => break result,
            Event::Call(tool, args) => (tool, serde_json::from_str(&args).unwrap_or(Value::Null)),
        };
        let reply = if stop.load(SeqCst) || cancelled.load(SeqCst) || late(deadline) {
            stop.store(true, SeqCst);
            json!({ "error_code": "script_stopped", "outcome": "not_sent" })
        } else {
            match tool.as_str() {
                "log" if logs.len() < MAX_LOGS => {
                    logs.push(args["line"].as_str().unwrap_or_default().chars().take(2000).collect::<String>());
                    json!({})
                }
                "log" => json!({}),
                "output" => {
                    let key = args["key"].as_str().unwrap_or_default();
                    let fits = args["value"].to_string().len() <= MAX_TEXT;
                    if fits && (outputs.len() < MAX_OUTPUTS || outputs.contains_key(key)) {
                        outputs.insert(key.into(), args["value"].clone());
                        json!({})
                    } else {
                        json!({ "error_code": "invalid_args", "hint": "output이 너무 많거나 큽니다" })
                    }
                }
                "sleep" => {
                    let until = Instant::now() + Duration::from_millis(args["ms"].as_u64().unwrap_or(0));
                    while Instant::now() < until && !cancelled.load(SeqCst) && !late(deadline) {
                        std::thread::sleep(Duration::from_millis(20).min(until.saturating_duration_since(Instant::now())));
                    }
                    json!({})
                }
                _ => {
                    calls += 1;
                    let reply = call(&tool, &args);
                    let outcome = reply["outcome"].as_str().unwrap_or("not_sent");
                    sent += usize::from(outcome == "sent");
                    unknown |= outcome == "unknown";
                    if let Some(code) = reply["error_code"].as_str() {
                        let hint = reply["hint"].as_str().unwrap_or_default().to_owned();
                        failure = Some((code.into(), hint, json!(tool)));
                        if outcome == "unknown" || !CATCHABLE.contains(&code) {
                            stop.store(true, SeqCst);
                        }
                    }
                    reply
                }
            }
        };
        if answers.send(reply.to_string()).is_err() {
            break Err("스크립트가 비정상 종료했습니다".into());
        }
    };

    let mut report = json!({
        "ok": finished.is_ok(),
        "outcome": if unknown { "unknown" } else if sent > 0 { "sent" } else { "not_sent" },
        "outputs": outputs, "logs": logs, "calls": calls, "mutating_calls": sent,
        "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    });
    match finished {
        Ok(result) if result.len() <= MAX_TEXT => {
            report["result"] = serde_json::from_str(&result).unwrap_or(Value::Null);
        }
        Ok(_) => report["result_truncated"] = json!(true),
        Err(error) => {
            // 스스로 던진 오류면 마지막 실패한 동작과 관계없을 수 있다.
            let stopped = stop.load(SeqCst);
            let related = failure.filter(|(code, ..)| stopped || error.contains(code.as_str()));
            let (code, hint, tool) = if cancelled.load(SeqCst) {
                ("cancelled".into(), "요청이 취소돼 멈췄습니다".into(), Value::Null)
            } else if let Some(related) = related {
                related
            } else if late(deadline) {
                ("script_timeout".into(), "제한 시간이 지났습니다. 이미 한 동작은 되돌려지지 않습니다".into(), Value::Null)
            } else if error.contains("wait_timeout") {
                ("wait_timeout".into(), "기다리던 화면이 나타나지 않았습니다".into(), json!("phone_wait"))
            } else {
                ("script_error".into(), String::new(), Value::Null)
            };
            report["error_code"] = json!(code);
            report["error"] = json!(error.chars().take(2000).collect::<String>());
            if !hint.is_empty() {
                report["hint"] = json!(hint);
            }
            if !tool.is_null() {
                report["failed_call"] = tool;
            }
        }
    }
    report
}

fn execute(
    code: &str,
    args: &str,
    deadline: Option<Instant>,
    stop: Arc<AtomicBool>,
    events: Sender<Event>,
    replies: Receiver<String>,
) -> Result<String, String> {
    let failed = |error: rquickjs::Error| error.to_string();
    let runtime = Runtime::new().map_err(failed)?;
    runtime.set_memory_limit(MEMORY);
    runtime.set_max_stack_size(STACK);
    runtime.set_interrupt_handler(Some(Box::new(move || {
        stop.load(SeqCst) || deadline.is_some_and(|deadline| Instant::now() > deadline)
    })));
    let context = Context::full(&runtime).map_err(failed)?;
    context.with(|context| {
        let call = Function::new(context.clone(), move |tool: String, args: String| -> String {
            let sent = events.send(Event::Call(tool, args));
            let reply = sent.ok().and_then(|()| replies.recv().ok());
            reply.unwrap_or_else(|| r#"{"error_code":"script_stopped"}"#.into())
        });
        context.globals().set("__call", call.map_err(failed)?).map_err(failed)?;
        let args = context.json_parse(args).map_err(failed)?;
        context.globals().set("args", args).map_err(failed)?;
        context.eval::<(), _>(PRELUDE).catch(&context).map_err(|error| error.to_string())?;
        // 줄 번호가 보낸 코드와 같게 첫 줄에 이어 붙인다.
        let wrapped = format!("(function(){{{code}\n}})()");
        let mut options = EvalOptions::default();
        // 짧게 쓴 스크립트도 돌 수 있게 엄격 모드를 강요하지 않는다.
        options.strict = false;
        let result = context.eval_with_options::<rquickjs::Value, _>(wrapped, options).catch(&context).map_err(|error| error.to_string())?;
        let text = context.json_stringify(result).catch(&context).map_err(|error| error.to_string())?;
        text.map_or(Ok("null".into()), |text| text.to_string().map_err(failed))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(code: &str) -> Value {
        let never = AtomicBool::new(false);
        run(code, &json!({ "label": "설정" }), Some(Duration::from_secs(3)), &never, |tool, args| match tool {
            "phone_click" if args["text"] == "없음" => json!({ "error_code": "no_match", "outcome": "not_sent", "hint": "없습니다" }),
            "phone_click" if args["text"] == "은행" => json!({ "error_code": "blocked_app", "outcome": "not_sent", "hint": "막힘" }),
            "phone_click" => json!({ "outcome": "sent", "clicked": args }),
            "find" => json!({ "matches": [{ "text": "합계 12,300원" }] }),
            "phone_wait" => json!({ "matched": false }),
            _ => json!({ "screen": args }),
        })
    }

    #[test]
    fn runs_steps_and_collects_results() {
        let report = script(
            r#"log("시작", {a:1}); click(args.label); output("값", 3);
            try { click("없음") } catch (e) { log(e.code) }
            return { total: readField({res_id:"total"}, {regex:"([0-9,]+)원"}), n: 7, seen: read({max_nodes: 20}) }"#,
        );
        assert_eq!(report["ok"], true, "{report}");
        assert_eq!(report["result"], json!({ "total": "12,300", "n": 7, "seen": { "format": "json", "max_nodes": 20 } }));
        assert_eq!(report["logs"], json!(["시작 {\"a\":1}", "no_match"]));
        assert_eq!(report["outputs"], json!({ "값": 3 }));
        assert_eq!((&report["outcome"], &report["calls"], &report["mutating_calls"]), (&json!("sent"), &json!(4), &json!(1)));
    }

    #[test]
    fn protection_ends_the_script_even_inside_try() {
        let report = script(r#"try { click("은행") } catch (e) {} click("다음"); return 1"#);
        assert_eq!((&report["ok"], &report["error_code"]), (&json!(false), &json!("blocked_app")), "{report}");
        assert_eq!(report["mutating_calls"], 0);
    }

    #[test]
    fn failures_are_explained() {
        for (code, expected) in [
            ("click('없음')", "no_match"),
            ("wait('끝')", "wait_timeout"),
            ("return 없는이름", "script_error"),
            ("return (", "script_error"),
            ("throw new Error('직접')", "script_error"),
            ("sleep(9000)", "script_error"),
            ("while (true) { try { while (true) {} } catch (e) {} }", "script_timeout"),
        ] {
            assert_eq!(script(code)["error_code"], expected, "{code}");
        }
    }

    #[test]
    fn has_no_way_out_and_can_be_cancelled() {
        let report = script("args.label = 'x'; return [typeof fetch, typeof require, typeof __call, typeof std, args.label]");
        assert_eq!(report["result"], json!(["undefined", "undefined", "undefined", "undefined", "설정"]));
        let cancelled = AtomicBool::new(true);
        let report = run("while(true){}", &json!({}), None, &cancelled, |_, _| json!({}));
        assert_eq!(report["error_code"], "cancelled");
    }
}
