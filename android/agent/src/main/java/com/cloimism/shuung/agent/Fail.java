package com.cloimism.shuung.agent;

import org.json.JSONException;
import org.json.JSONObject;

/** 하지 못한 이유. 코드는 에이전트가 분기하는 데 쓰고, 설명은 다음에 할 일을 알려 준다. */
final class Fail extends Exception {
    final String code;
    /** 입력이 이미 전달됐을 수 있으면 unknown. */
    String outcome = "not_sent";
    final JSONObject extra = new JSONObject();

    Fail(String code, String hint) {
        super(hint);
        this.code = code;
    }

    Fail with(String key, Object value) {
        try {
            extra.put(key, value);
        } catch (JSONException impossible) {
            throw new IllegalStateException(impossible);
        }
        return this;
    }

    Fail unknown() {
        outcome = "unknown";
        return this;
    }

    static Fail args(String hint) {
        return new Fail("invalid_args", hint);
    }
}
