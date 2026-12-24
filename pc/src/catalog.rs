//! 에이전트에게 알려 주는 도구 목록과 인자 검사.

use std::sync::LazyLock;

use serde_json::{Map, Value, json};

use crate::Access;

pub(crate) struct Tool {
    pub name: &'static str,
    pub needs: Access,
    title: &'static str,
    description: &'static str,
    input: Value,
}

/// 스크립트 안에서만 쓰는 동작. 도구 목록에는 나오지 않는다.
const FIND: &str = "find";

pub(crate) static TOOLS: LazyLock<Vec<Tool>> = LazyLock::new(tools);

pub(crate) fn tool(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|tool| tool.name == name)
}

/// `tools/list`의 답.
pub(crate) fn list() -> Value {
    let describe = |tool: &Tool| {
        json!({
            "name": tool.name, "title": tool.title, "description": tool.description, "inputSchema": tool.input,
            "annotations": { "readOnlyHint": tool.needs != Access::Control },
        })
    };
    TOOLS.iter().filter(|tool| tool.name != FIND).map(describe).collect()
}

impl Tool {
    /// 휴대폰에 닿기 전에 잘못된 인자를 거른다. 모르는 이름이 있으면 뜻이 달라질 수 있어 거부한다.
    pub(crate) fn check(&self, args: &Value) -> Result<(), String> {
        check(&self.input, args, "인자")
    }
}

fn check(schema: &Value, value: &Value, at: &str) -> Result<(), String> {
    let fits = |name: &str| match name {
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "object" => value.is_object(),
        _ => false,
    };
    let known = match &schema["type"] {
        Value::String(name) => fits(name),
        Value::Array(names) => names.iter().filter_map(Value::as_str).any(fits),
        _ => true,
    };
    if !known {
        return Err(format!("{at}의 형식이 다릅니다. {}이어야 합니다", schema["type"]));
    }
    if let Some(allowed) = schema["enum"].as_array()
        && !allowed.contains(value)
    {
        return Err(format!("{at}은(는) {} 중 하나여야 합니다", schema["enum"]));
    }
    if let Some(number) = value.as_f64() {
        let low = schema["minimum"].as_f64().is_some_and(|least| number < least);
        let high = schema["maximum"].as_f64().is_some_and(|most| number > most);
        if low || high {
            return Err(format!("{at}은(는) {}~{} 사이여야 합니다", schema["minimum"], schema["maximum"]));
        }
    }
    if let (Some(text), Some(most)) = (value.as_str(), schema["maxLength"].as_u64())
        && text.encode_utf16().count() as u64 > most
    {
        return Err(format!("{at}이(가) {most}자보다 깁니다"));
    }
    let (Some(fields), Some(properties)) = (value.as_object(), schema["properties"].as_object()) else { return Ok(()) };
    for (name, field) in fields {
        let Some(schema) = properties.get(name) else { return Err(format!("{at}에 모르는 이름이 있습니다: {name}")) };
        check(schema, field, name)?;
    }
    let missing = schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str);
    match missing.into_iter().find(|name| !fields.contains_key(*name)) {
        Some(name) => Err(format!("{at}에 {name}이(가) 필요합니다")),
        None => Ok(()),
    }
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

/// 객체 여러 개의 속성을 하나로 모은다.
fn merge(parts: &[&Value]) -> Value {
    let mut all = Map::new();
    for part in parts {
        all.extend(part.as_object().cloned().unwrap_or_default());
    }
    Value::Object(all)
}

#[allow(clippy::too_many_lines)]
fn tools() -> Vec<Tool> {
    let text = || json!({ "type": "string" });
    let label = || json!({ "type": "string", "maxLength": 500 });
    let flag = |about: &str| json!({ "type": "boolean", "description": about });
    let number = |least: i64, most: i64, about: &str| json!({ "type": "integer", "minimum": least, "maximum": most, "description": about });
    let pixel = || json!({ "type": "integer", "minimum": 0, "maximum": 100_000 });
    let node = || json!({ "type": "integer", "minimum": 1, "maximum": i32::MAX, "description": "화면 목록의 [번호]" });
    let choice = |names: &[&str], about: &str| json!({ "type": "string", "enum": names, "description": about });

    let base = json!({
        "text": label(), "desc": label(), "hint": label(), "text_regex": label(), "res_id": label(), "class": label(),
        "editable": { "type": "boolean" }, "clickable": { "type": "boolean" },
    });
    let container = |about: &str| {
        let mut schema = object(base.clone(), &[]);
        schema["type"] = json!(["string", "object"]);
        schema["description"] = json!(about);
        schema
    };
    let within = json!({ "within": container("이 안에서만 찾기: 줄이나 카드의 글, \"#res_id\", 선택자") });
    let index = json!({ "index": number(0, 10_000, "여럿일 때 화면 순서(0부터)") });
    let selector = merge(&[&base, &within, &index]);
    let target = |about: &str| {
        let mut schema = object(selector.clone(), &[]);
        schema["description"] = json!(about);
        schema
    };

    let phone = json!({ "phone": { "type": "string", "description": "휴대폰 이름. 허용된 휴대폰이 하나면 생략" } });
    let settle = json!({ "settle": choice(&["normal", "fast", "none"], "화면이 잠잠해지기를 기다리는 정도. 기본 normal") });
    let tree = json!({ "return_tree": flag("동작 뒤의 화면을 함께 받기. 기본 true") });
    let picture = json!({ "return_screenshot": flag("동작 뒤의 그림도 받기") });
    let space = json!({
        "coord_space": choice(&["screen", "screenshot"], "좌표가 휴대폰 화면(기본)인지 받은 그림 위인지"),
        "screenshot_id": { "type": "string", "description": "좌표를 읽은 그림" },
    });
    let ends = json!({ "x1": pixel(), "y1": pixel(), "x2": pixel(), "y2": pixel() });
    let empty = json!({});

    let make = |name, needs, title, description, parts: &[&Value], required: &[&str]| Tool {
        name,
        needs,
        title,
        description,
        input: object(merge(parts), required),
    };
    let (off, read, control) = (Access::Off, Access::Read, Access::Control);
    vec![
        make("phone_list", off, "휴대폰 목록", "등록한 휴대폰의 이름과 모델, 허용된 일(off, read, control), 연결할 수 있는지.", &[&empty], &[]),
        make(
            "phone_status",
            read,
            "휴대폰 상태",
            "화면과 잠금, 맨 앞의 앱, 키보드, 보호 여부(guard), 알림 접근, 최근 동작(last_actions). 동작 결과가 unknown이면 다시 하기 전에 확인하세요.",
            &[&phone],
            &[],
        ),
        make(
            "phone_get_tree",
            read,
            "화면 읽기",
            "지금 화면의 글과 단추를 한 줄에 하나씩: [번호] 종류 \"글\" desc hint #res_id 상태 [왼쪽,위,오른쪽,아래]. 동작 도구가 이미 화면을 돌려주므로 바로 다시 부를 필요는 없습니다.",
            &[
                &phone,
                &settle,
                &json!({
                    "format": choice(&["compact", "json"], "기본 compact"),
                    "only_interactive": flag("글과 누를 수 있는 것만. 기본 true"),
                    "max_nodes": number(10, 300, "기본 120"),
                }),
            ],
            &[],
        ),
        make(
            "phone_screenshot",
            read,
            "화면 그림",
            "화면을 JPEG로 받습니다. 글로 읽히지 않는 화면에만 쓰세요. grid는 그림 좌표 눈금, center_x와 center_y와 zoom은 확대, crop은 자르기. 받은 screenshot_id로 그림 위의 좌표를 누를 수 있고 file_id는 5분 동안 phone_files에 쓸 수 있습니다.",
            &[
                &phone,
                &space,
                &json!({
                    "grid": flag("눈금 긋기"), "grid_step": number(10, 200, "눈금 간격(그림 픽셀)"),
                    "center_x": pixel(), "center_y": pixel(),
                    "zoom": { "type": "number", "minimum": 1, "maximum": 16 },
                    "crop": object(merge(&[&space, &json!({
                        "x": pixel(), "y": pixel(), "width": number(1, 100_000, "가로"), "height": number(1, 100_000, "세로"),
                    })]), &["x", "y", "width", "height"]),
                    "max_width": number(240, 1080, "그림의 가로. 기본 720"), "quality": number(30, 95, "기본 75"),
                }),
            ],
            &[],
        ),
        make(
            "phone_wait",
            read,
            "기다리기",
            "적은 조건(글, 사라질 글, 앱, 선택자)이 모두 맞을 때까지 기다린 뒤 화면을 돌려줍니다. 시간이 지나면 matched:false입니다.",
            &[
                &phone,
                &settle,
                &tree,
                &base,
                &within,
                &json!({
                    "text_gone": label(), "package": text(), "exact": flag("글이 정확히 같아야 함"),
                    "timeout_ms": number(0, 10_000, "기본 5000"),
                }),
            ],
            &[],
        ),
        make(
            "phone_click",
            control,
            "누르기",
            "한 번 누릅니다. node_id, 선택자(그대로 적거나 target 안에), x와 y 중 하나만 적습니다. 맞는 것이 여럿이면 누르지 않고 candidates를 돌려줍니다.",
            &[
                &phone,
                &selector,
                &settle,
                &tree,
                &picture,
                &space,
                &json!({
                    "node_id": node(), "target": target("선택자를 묶어 적는 자리"), "x": pixel(), "y": pixel(),
                    "long_click": flag("길게 누르기"), "double_click": flag("두 번 누르기"),
                }),
            ],
            &[],
        ),
        make(
            "phone_type",
            control,
            "글자 입력",
            "입력 칸의 글을 바꿉니다(append면 이어 쓰기). 칸은 지금 커서가 있는 곳, node_id, target 순으로 정합니다. submit은 키보드의 완료, 검색 단추입니다. value_matches를 확인하고, submit_sent가 true면 다시 보내지 마세요.",
            &[
                &phone,
                &settle,
                &tree,
                &json!({
                    "text": { "type": "string", "maxLength": 20_000 }, "node_id": node(), "target": target("입력 칸의 선택자"),
                    "append": flag("이어 쓰기"), "submit": flag("입력 뒤 완료 단추"),
                    "ime_fallback": flag("입력 칸이 화면 목록에 없는 앱에 붙여 넣기. 먼저 칸을 눌러 키보드를 여세요"),
                }),
            ],
            &[],
        ),
        make(
            "phone_scroll",
            control,
            "스크롤",
            "방향대로 한 번 넘기거나, until_text가 보일 때까지 넘기거나, x1,y1에서 x2,y2로 밉니다. 세 방법을 섞지 마세요.",
            &[
                &phone,
                &settle,
                &tree,
                &space,
                &ends,
                &json!({
                    "direction": choice(&["down", "up", "left", "right"], "기본 down"), "node_id": node(), "until_text": label(),
                    "exact": flag("until_text가 정확히 같아야 함"), "max_scrolls": number(1, 25, "until_text를 찾을 때 최대 횟수. 기본 8"),
                    "duration_ms": number(50, 3000, "좌표로 밀 때 걸리는 시간. 기본 300"),
                }),
            ],
            &[],
        ),
        make(
            "phone_drag",
            control,
            "끌기",
            "길게 누른 뒤 끌어 놓습니다. 시작과 끝을 각각 node_id, 선택자, 좌표 중 하나로 적습니다. 슬라이더나 그림판은 hold_ms:0.",
            &[
                &phone,
                &settle,
                &tree,
                &picture,
                &space,
                &ends,
                &json!({
                    "from_node_id": node(), "from": target("시작"), "to_node_id": node(), "to": target("끝"),
                    "hold_ms": number(0, 3000, "기본 500"), "duration_ms": number(50, 5000, "기본 500"),
                }),
            ],
            &[],
        ),
        make(
            "phone_pinch",
            control,
            "두 손가락 확대",
            "scale이 1보다 크면 확대, 작으면 축소합니다. 가운데는 node_id나 center_x, center_y이고 기본은 화면 한가운데입니다.",
            &[
                &phone,
                &settle,
                &tree,
                &picture,
                &space,
                &json!({
                    "scale": { "type": "number", "minimum": 0.1, "maximum": 10 }, "node_id": node(), "center_x": pixel(), "center_y": pixel(),
                    "duration_ms": number(100, 2000, "기본 400"),
                }),
            ],
            &["scale"],
        ),
        make(
            "phone_key",
            control,
            "특수 키",
            "키보드의 특수 키를 보냅니다. 글자는 phone_type을 쓰세요.",
            &[
                &phone,
                &settle,
                &tree,
                &json!({
                    "key": choice(&["enter", "backspace", "delete", "tab", "escape", "move_home", "move_end", "page_up", "page_down",
                        "select_all", "dpad_up", "dpad_down", "dpad_left", "dpad_right", "dpad_center"], "키"),
                    "repeat": number(1, 20, "기본 1"),
                }),
            ],
            &["key"],
        ),
        make(
            "phone_global_action",
            control,
            "시스템 동작",
            "뒤로, 홈, 최근 앱, 알림창, 빠른 설정, 알림창 닫기, 화면 켜기(wake), 잠그기(lock). wake는 비밀번호 없는 잠금만 풉니다. lock은 사용자가 요청했을 때만 쓰세요. 보호된 화면에서는 home으로만 나갈 수 있습니다.",
            &[
                &phone,
                &settle,
                &tree,
                &json!({ "action": choice(&["back", "home", "recents", "notifications", "quick_settings", "dismiss_notifications", "wake", "lock"], "동작") }),
            ],
            &["action"],
        ),
        make("phone_list_apps", read, "앱 목록", "열 수 있는 앱의 이름과 패키지.", &[&phone, &json!({ "query": text() })], &[]),
        make(
            "phone_open_app",
            control,
            "앱 열기",
            "이름이나 패키지로 앱을 열고, 앞에 나올 때까지 기다린 뒤 화면을 돌려줍니다. launched를 확인하세요.",
            &[&phone, &settle, &tree, &json!({ "app": text(), "timeout_ms": number(0, 10_000, "기본 8000") })],
            &["app"],
        ),
        make(
            "phone_open_url",
            control,
            "주소 열기",
            "http(s) 주소를 엽니다. 앱으로 이어지는 주소면 wait_package에 그 앱을 적습니다. 앱 전용 주소는 allow_deep_link가 필요합니다.",
            &[
                &phone,
                &settle,
                &tree,
                &json!({
                    "url": { "type": "string", "maxLength": 8000 }, "allow_deep_link": flag("앱 전용 주소 허용"), "wait_package": text(),
                    "timeout_ms": number(0, 10_000, "wait_package를 기다리는 시간. 기본 8000"),
                }),
            ],
            &["url"],
        ),
        make(
            "phone_clipboard",
            control,
            "클립보드",
            "휴대폰 클립보드의 글을 읽거나 바꿉니다. 사용자가 요청했을 때만 쓰세요. 붙여 넣지는 않습니다.",
            &[&phone, &json!({ "action": choice(&["read", "write"], "읽기, 쓰기"), "text": { "type": "string", "maxLength": 100_000 } })],
            &["action"],
        ),
        make(
            "phone_read_list",
            control,
            "목록 모두 읽기",
            "스크롤하며 목록의 줄을 겹치지 않게 모읍니다. 다 읽었다고 말하기 전에 stopped_by와 truncated를 확인하세요.",
            &[
                &phone,
                &settle,
                &within,
                &json!({
                    "return_tree": flag("끝난 뒤 화면도 받기. 기본 false"),
                    "direction": choice(&["down", "up"], "기본 down"), "item_res_id": text(), "group_selector": container("구역 제목"),
                    "max_items": number(1, 500, "기본 100"), "max_scrolls": number(0, 30, "기본 10"),
                    "stop_on_text": label(), "exact": flag("stop_on_text가 정확히 같아야 함"), "stop_regex": label(),
                }),
            ],
            &[],
        ),
        make(
            "phone_notifications",
            read,
            "알림 읽기",
            "최근 알림. 화면이 꺼져 있어도 됩니다. 답장할 수 있으면 reply_key, 단추가 있으면 actions[].action_key가 있습니다. 보호된 앱의 알림은 빼고 수만 알려 줍니다.",
            &[
                &phone,
                &json!({ "limit": number(1, 100, "기본 30"), "only_replyable": flag("답장할 수 있는 것만"), "package_filter": text() }),
            ],
            &[],
        ),
        make(
            "phone_reply_notification",
            control,
            "알림에 답장",
            "앱을 열지 않고 알림에서 바로 답장합니다. 보낼 내용은 사용자가 허락한 것이어야 합니다. operation_id를 새로 정해 적으면 같은 요청을 다시 해도 한 번만 보냅니다.",
            &[
                &phone,
                &json!({
                    "reply_key": text(), "message": { "type": "string", "maxLength": 10_000 }, "operation_id": { "type": "string", "maxLength": 128 },
                    "allow_duplicate": flag("1분 안에 같은 답장을 또 보내기"),
                }),
            ],
            &["reply_key", "message"],
        ),
        make(
            "phone_notification_action",
            control,
            "알림의 단추 누르기",
            "phone_notifications가 알려 준 action_key의 단추를 누릅니다. 한 번 쓴 열쇠는 다시 쓸 수 없습니다.",
            &[&phone, &settle, &tree, &json!({ "action_key": text() })],
            &["action_key"],
        ),
        make(
            "phone_files",
            control,
            "파일 주고받기",
            "write: PC에서 휴대폰으로(data_base64 또는 pc_file). copy: 받은 그림(file_id)을 휴대폰에 저장. list, get: 휴대폰의 Download/Shuung에서 PC로. PC 쪽 파일은 다운로드의 Shuung 폴더만 씁니다. 8MB까지, 덮어쓰지 않습니다.",
            &[
                &phone,
                &json!({
                    "action": choice(&["write", "copy", "list", "get"], "동작"),
                    "destination": choice(&["gallery", "downloads"], "사진첩(JPG, PNG, WebP)이나 다운로드(PDF, TXT, CSV도)"),
                    "filename": { "type": "string", "maxLength": 120 }, "data_base64": text(),
                    "pc_file": { "type": "string", "maxLength": 120, "description": "PC의 다운로드/Shuung 폴더에 있는 파일 이름" },
                    "source": { "type": "string", "description": "그림의 file_id" },
                    "operation_id": { "type": "string", "maxLength": 128, "description": "같은 요청을 다시 해도 한 번만 저장" },
                    "query": text(), "limit": number(1, 50, "기본 20"),
                }),
            ],
            &["action"],
        ),
        make(
            "phone_request_control",
            control,
            "사용자에게 넘기기",
            "로그인처럼 사용자가 직접 해야 할 때 PC에 그 휴대폰의 미러링 창을 엽니다. 무엇을 해야 하는지 알려 주고 멈추세요. 사용자가 창을 닫을 때까지 다른 도구는 owner_control로 거부되고, 닫으면 이어서 할 수 있습니다.",
            &[&phone],
            &[],
        ),
        make("phone_release", read, "휴대폰 놓기", "할 일이 모두 끝나면 부릅니다. 다른 에이전트가 바로 쓸 수 있습니다. 중간에는 부르지 마세요.", &[&phone], &[]),
        make(
            "phone_script",
            control,
            "스크립트 실행",
            "여러 동작을 JavaScript로 한 번에 합니다(async 없음, 32KB까지). return한 값이 result입니다. 쓸 수 있는 함수는 자료 shuung://script-api에 있습니다: status, read, find, readField, click, type, scroll, drag, pinch, key, wait, globalAction, openApp, openUrl, apps, notifications, replyNotification, notificationAction, readList, sleep, log, output, args.",
            &[
                &phone,
                &json!({
                    "code": { "type": "string", "maxLength": 32_768 }, "args": { "type": "object" },
                    "timeout_ms": number(1, 3_600_000, "제한 시간. 생략하면 없음"),
                }),
            ],
            &["code"],
        ),
        make(
            "phone_run_script",
            control,
            "저장한 스크립트 실행",
            "phone_scripts로 저장한 스크립트를 이름으로 실행합니다.",
            &[&phone, &json!({ "name": text(), "args": { "type": "object" }, "timeout_ms": number(1, 3_600_000, "제한 시간. 생략하면 없음") })],
            &["name"],
        ),
        make(
            "phone_scripts",
            control,
            "스크립트 관리",
            "저장한 스크립트를 보고(list, get), 저장하고(save), 지웁니다(delete). 사용자가 되풀이하려는 일만 저장하세요. 이름은 영문 소문자, 숫자, -, _.",
            &[&json!({
                "action": choice(&["list", "get", "save", "delete"], "동작"), "name": { "type": "string", "maxLength": 64 },
                "code": { "type": "string", "maxLength": 32_768 }, "description": { "type": "string", "maxLength": 500 },
            })],
            &["action"],
        ),
        make(
            FIND,
            read,
            "",
            "",
            &[&phone, &settle, &json!({ "target": target(""), "max": number(1, 200, "기본 50") })],
            &["target"],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_described_and_says_whether_it_changes_the_phone() {
        let list = list();
        let list = list.as_array().map(Vec::as_slice).unwrap_or_default();
        assert_eq!(list.len(), 26);
        for tool in list {
            assert!(!tool["description"].as_str().unwrap_or_default().is_empty(), "{tool}");
            assert_eq!(tool["inputSchema"]["additionalProperties"], false);
        }
        let changes = |name: &str| list.iter().any(|tool| tool["name"] == name && tool["annotations"]["readOnlyHint"] == false);
        assert!(changes("phone_click") && changes("phone_clipboard") && !changes("phone_get_tree") && !changes(FIND));
    }

    #[test]
    fn wrong_arguments_are_stopped_before_the_phone() {
        let bad = [
            ("phone_click", json!({ "nodeid": 3 })),
            ("phone_click", json!({ "x": -1, "y": 3 })),
            ("phone_click", json!({ "text": null })),
            ("phone_click", json!({ "target": { "text": "a", "node_id": 3 } })),
            ("phone_click", json!({ "text": "a", "within": { "within": "b" } })),
            ("phone_key", json!({})),
            ("phone_key", json!({ "key": "power" })),
            ("phone_key", json!({ "key": "enter", "repeat": 21 })),
            ("phone_pinch", json!({ "scale": "2" })),
            ("phone_get_tree", json!({ "max_nodes": 20.5 })),
            ("phone_get_tree", json!([])),
        ];
        for (name, args) in bad {
            assert!(tool(name).is_some_and(|tool| tool.check(&args).is_err()), "{name} {args}");
        }
        let good = [
            ("phone_click", json!({ "text": "보내기", "within": "#list", "index": 0 })),
            ("phone_click", json!({ "target": { "desc": "더보기", "within": { "text": "오전 7:45" } } })),
            ("phone_pinch", json!({ "scale": 2 })),
            ("phone_type", json!({ "text": "" })),
        ];
        for (name, args) in good {
            assert_eq!(tool(name).map(|tool| tool.check(&args)), Some(Ok(())), "{name} {args}");
        }
    }
}
