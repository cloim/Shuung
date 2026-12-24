package com.cloimism.shuung.agent;

import android.app.UiAutomation;
import android.os.SystemClock;
import android.view.InputDevice;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.MotionEvent;

/** 손가락과 키보드 입력. */
final class Input {
    private static final int STEP_MS = 10;

    private final UiAutomation ui;

    Input(UiAutomation ui) {
        this.ui = ui;
    }

    void tap(int x, int y, int holdMs) throws Fail {
        stroke(new float[][]{{x, y, x, y}}, 0, holdMs, 0);
    }

    /** 누른 채 기다렸다가(hold) 옮기고(duration), 끝에서 잠깐 멈춘 뒤 뗀다(rest). */
    void swipe(int x1, int y1, int x2, int y2, int holdMs, int durationMs, int restMs) throws Fail {
        stroke(new float[][]{{x1, y1, x2, y2}}, holdMs, durationMs, restMs);
    }

    void pinch(int x, int y, float from, float to, int durationMs) throws Fail {
        // 엄지와 검지처럼 비스듬히 벌린다.
        float a = from / 2 * 0.7f, b = to / 2 * 0.7f;
        stroke(new float[][]{{x - a, y + a, x - b, y + b}, {x + a, y - a, x + b, y - b}}, 0, durationMs, 60);
    }

    private void stroke(float[][] paths, int holdMs, int durationMs, int restMs) throws Fail {
        long down = SystemClock.uptimeMillis();
        int fingers = paths.length;
        if (!touch(down, MotionEvent.ACTION_DOWN, paths, 1, 0)) throw new Fail("input_refused", "휴대폰이 터치를 받지 않았습니다");
        boolean sent = true;
        for (int i = 1; i < fingers; i++) {
            sent &= touch(down, MotionEvent.ACTION_POINTER_DOWN | i << MotionEvent.ACTION_POINTER_INDEX_SHIFT, paths, i + 1, 0);
        }
        SystemClock.sleep(holdMs);
        long start = SystemClock.uptimeMillis();
        for (long passed = 0; passed < durationMs; passed = SystemClock.uptimeMillis() - start) {
            boolean still = paths[0][0] == paths[0][2] && paths[0][1] == paths[0][3];
            if (!still) sent &= touch(down, MotionEvent.ACTION_MOVE, paths, fingers, (float) passed / durationMs);
            SystemClock.sleep(STEP_MS);
        }
        if (durationMs > 0) sent &= touch(down, MotionEvent.ACTION_MOVE, paths, fingers, 1);
        SystemClock.sleep(restMs);
        for (int i = fingers - 1; i > 0; i--) {
            sent &= touch(down, MotionEvent.ACTION_POINTER_UP | i << MotionEvent.ACTION_POINTER_INDEX_SHIFT, paths, i + 1, 1);
        }
        sent &= touch(down, MotionEvent.ACTION_UP, paths, 1, 1);
        if (!sent) throw new Fail("input_interrupted", "터치가 중간에 끊겼습니다. 화면을 먼저 확인해 주세요").unknown();
    }

    private boolean touch(long down, int action, float[][] paths, int fingers, float progress) {
        MotionEvent.PointerProperties[] properties = new MotionEvent.PointerProperties[fingers];
        MotionEvent.PointerCoords[] coords = new MotionEvent.PointerCoords[fingers];
        for (int i = 0; i < fingers; i++) {
            properties[i] = new MotionEvent.PointerProperties();
            properties[i].id = i;
            properties[i].toolType = MotionEvent.TOOL_TYPE_FINGER;
            coords[i] = new MotionEvent.PointerCoords();
            coords[i].x = paths[i][0] + (paths[i][2] - paths[i][0]) * progress;
            coords[i].y = paths[i][1] + (paths[i][3] - paths[i][1]) * progress;
            coords[i].pressure = 1;
            coords[i].size = 1;
        }
        MotionEvent event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, fingers, properties, coords, 0, 0, 1, 1,
                0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0);
        try {
            // 손을 떼는 것까지는 앱이 처리하기를 기다린다.
            return ui.injectInputEvent(event, action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_DOWN);
        } finally {
            event.recycle();
        }
    }

    void key(int code, int meta) throws Fail {
        long now = SystemClock.uptimeMillis();
        for (int action : new int[]{KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP}) {
            KeyEvent event = new KeyEvent(now, SystemClock.uptimeMillis(), action, code, 0, meta, KeyCharacterMap.VIRTUAL_KEYBOARD, 0,
                    0, InputDevice.SOURCE_KEYBOARD);
            if (!ui.injectInputEvent(event, true)) {
                Fail refused = new Fail("input_refused", "휴대폰이 키를 받지 않았습니다");
                throw action == KeyEvent.ACTION_DOWN ? refused : refused.unknown();
            }
        }
    }

    static int keyCode(String name) throws Fail {
        switch (name) {
            case "enter": return KeyEvent.KEYCODE_ENTER;
            case "backspace": return KeyEvent.KEYCODE_DEL;
            case "delete": return KeyEvent.KEYCODE_FORWARD_DEL;
            case "tab": return KeyEvent.KEYCODE_TAB;
            case "escape": return KeyEvent.KEYCODE_ESCAPE;
            case "move_home": return KeyEvent.KEYCODE_MOVE_HOME;
            case "move_end": return KeyEvent.KEYCODE_MOVE_END;
            case "page_up": return KeyEvent.KEYCODE_PAGE_UP;
            case "page_down": return KeyEvent.KEYCODE_PAGE_DOWN;
            case "select_all": return KeyEvent.KEYCODE_A;
            case "dpad_up": return KeyEvent.KEYCODE_DPAD_UP;
            case "dpad_down": return KeyEvent.KEYCODE_DPAD_DOWN;
            case "dpad_left": return KeyEvent.KEYCODE_DPAD_LEFT;
            case "dpad_right": return KeyEvent.KEYCODE_DPAD_RIGHT;
            case "dpad_center": return KeyEvent.KEYCODE_DPAD_CENTER;
            default: throw Fail.args("모르는 키입니다: " + name);
        }
    }
}
