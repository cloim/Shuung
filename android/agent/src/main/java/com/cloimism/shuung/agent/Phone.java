package com.cloimism.shuung.agent;

import android.app.ActivityManager;
import android.app.KeyguardManager;
import android.app.UiAutomation;
import android.accessibilityservice.AccessibilityService;
import android.content.ClipData;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.graphics.Bitmap;
import android.graphics.Point;
import android.graphics.Rect;
import android.hardware.display.DisplayManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.PowerManager;
import android.os.SystemClock;
import android.util.Base64;
import android.view.Display;
import android.view.KeyEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/** 에이전트의 요청 하나하나를 처리한다. 인자의 이름과 형식은 PC가 먼저 검사한다. */
final class Phone {
    private static final int MAX_NODES = 120;
    private static final int LONG_PRESS_MS = 700;

    private final Context context;
    private final Screen screen = new Screen();
    /** 최근 그림이 화면의 어디를 보여 주는지. 그림 위의 좌표를 화면 좌표로 바꾸는 데 쓴다. */
    private final Map<String, Shot> shots = new LinkedHashMap<>() {
        @Override
        protected boolean removeEldestEntry(Map.Entry<String, Shot> eldest) {
            return size() > 8;
        }
    };
    private int shotCount;
    /** 최근에 알려 준 알림 열쇠의 앱. */
    private final Map<String, String> noticeApps = new HashMap<>();

    private static final class Shot {
        Picture picture;
        String shape;
        int rotation;
    }

    Phone(Context context) {
        this.context = context;
    }

    Screen screen() {
        return screen;
    }

    /** 사용자가 휴대폰의 슈웅에서 연결 대기를 켜 두었는지. */
    boolean standingBy() {
        for (ActivityManager.RunningServiceInfo service : context.getSystemService(ActivityManager.class).getRunningServices(1000)) {
            if (service.service.getClassName().equals(Guard.SHUUNG + ".ShuungService")) return service.foreground;
        }
        return false;
    }

    JSONObject run(String tool, JSONObject args) throws Fail, JSONException {
        Point size = new Point();
        display().getRealSize(size);
        screen.size(size.x, size.y);
        switch (tool) {
            case "status": return status();
            case "release": return release();
            case "list_apps": return new JSONObject().put("apps", apps(args.optString("query")));
            case "notifications": return notifications(args);
            case "reply_notification": return reply(args);
            case "files": return files(args);
            case "global_action": return globalAction(args);
            case "open_app": return openApp(args);
            case "open_url": return openUrl(args);
            default:
        }
        check();
        try {
            return onScreen(tool, args);
        } catch (Fail fail) {
            if (!fail.code.equals("obscured")) throw fail;
            // 아무것도 누르기 전이다. 화면이 바뀌는 중이었을 수 있어 잠잠해진 뒤 한 번만 다시 본다.
            screen.settle("normal");
            check();
            return onScreen(tool, args);
        }
    }

    private JSONObject onScreen(String tool, JSONObject args) throws Fail, JSONException {
        switch (tool) {
            case "get_tree": return tree(args);
            case "find": return find(args);
            case "screenshot": return screenshot(args);
            case "wait": return waitFor(args);
            case "click": return click(args);
            case "type": return type(args);
            case "scroll": return scroll(args);
            case "drag": return drag(args);
            case "pinch": return pinch(args);
            case "key": return key(args);
            case "clipboard": return clipboard(args);
            case "read_list": return readList(args);
            case "notification_action": return noticeAction(args);
            default: throw Fail.args("모르는 요청입니다: " + tool);
        }
    }

    // ---- 상태와 보호 ----

    private Display display() {
        return context.getSystemService(DisplayManager.class).getDisplay(Display.DEFAULT_DISPLAY);
    }

    private boolean awake() {
        return context.getSystemService(PowerManager.class).isInteractive();
    }

    private KeyguardManager keyguard() {
        return context.getSystemService(KeyguardManager.class);
    }

    /** 잠겨 있거나 보호할 화면이면 여기서 멈춘다. 읽거나 누르기 전, 그리고 읽은 뒤에 부른다. */
    private void check() throws Fail {
        checkLock();
        Guard.check(Shell.dump("window", "visible"), () -> Shell.dump("notification"));
    }

    private void checkLock() throws Fail {
        if (!awake() || keyguard().isKeyguardLocked()) {
            throw new Fail("device_locked", keyguard().isDeviceLocked()
                    ? "휴대폰이 잠겨 있습니다. 사용자에게 잠금을 풀어 달라고 해 주세요"
                    : "화면이 꺼져 있습니다. phone_global_action의 wake로 켤 수 있습니다")
                    .with("credential_required", keyguard().isDeviceLocked());
        }
    }

    private JSONObject status() throws JSONException {
        JSONObject status = new JSONObject().put("model", Build.MODEL).put("android", Build.VERSION.RELEASE)
                .put("screen_on", awake()).put("is_locked", keyguard().isKeyguardLocked())
                .put("credential_required", keyguard().isDeviceLocked())
                .put("screen_size", screen.size().width() + "x" + screen.size().height()).put("rotation", display().getRotation() * 90)
                .put("holding_screen", screen.held());
        String guard = "none";
        try {
            check();
            Screen.Snapshot shot = screen.take();
            status.put("foreground_package", shot.pkg).put("ime_visible", shot.ime);
        } catch (Fail fail) {
            guard = fail.code;
        }
        status.put("guard", guard);
        try {
            status.put("notification_access", Shell.ask("status", new Bundle()).getBoolean("notification_access"));
        } catch (Fail fail) {
            status.put("notification_access", false).put("notification_issue", fail.code);
        }
        return status;
    }

    private JSONObject release() throws JSONException {
        boolean held = screen.held();
        screen.release();
        return new JSONObject().put("released", held);
    }

    // ---- 결과에 화면 붙이기 ----

    private JSONObject sent() throws JSONException {
        return new JSONObject().put("outcome", "sent");
    }

    /** 입력한 뒤 화면이 잠잠해지면 읽어 붙인다. 보호 화면으로 넘어갔으면 입력은 성공으로 두고 화면만 뺀다. */
    private JSONObject after(JSONObject args, JSONObject result, String before) throws JSONException {
        boolean tree = args.optBoolean("return_tree", true), picture = args.optBoolean("return_screenshot", false);
        if (!tree && !picture && !args.has("settle")) return result;
        try {
            screen.settle(args.optString("settle", "normal"));
            check();
            Screen.Snapshot shot = screen.take();
            Object seen = tree ? Screen.render(shot, false, true, MAX_NODES) : null;
            check();
            if (before != null) result.put("app_changed", !before.equals(shot.pkg));
            if (tree) result.put("screen", seen);
        } catch (Fail fail) {
            result.put("screen_error", fail.code).put("hint", fail.getMessage());
            return result;
        }
        if (picture) {
            try {
                for (Map.Entry<String, Object> entry : entries(capture(screen.size(), 720, 75, -1))) result.put(entry.getKey(), entry.getValue());
            } catch (Fail fail) {
                result.put("screenshot_error", fail.code);
            }
        }
        return result;
    }

    private static List<Map.Entry<String, Object>> entries(JSONObject json) throws JSONException {
        List<Map.Entry<String, Object>> entries = new ArrayList<>();
        for (java.util.Iterator<String> keys = json.keys(); keys.hasNext(); ) {
            String key = keys.next();
            entries.add(Map.entry(key, json.get(key)));
        }
        return entries;
    }

    // ---- 읽기 ----

    private JSONObject tree(JSONObject args) throws Fail, JSONException {
        screen.settle(args.optString("settle", "normal"));
        boolean json = args.optString("format", "compact").equals("json");
        Object seen = Screen.render(screen.take(), json, args.optBoolean("only_interactive", true), args.optInt("max_nodes", MAX_NODES));
        check();
        return new JSONObject().put("screen", seen);
    }

    /** 스크립트의 find. 모으지 않은 각 요소의 글을 돌려준다. */
    private JSONObject find(JSONObject args) throws Fail, JSONException {
        screen.settle(args.optString("settle", "fast"));
        Screen.Snapshot shot = screen.take();
        List<Node> found = Selector.of(args.getJSONObject("target")).find(shot.nodes);
        JSONArray matches = new JSONArray();
        for (Node node : found) {
            if (matches.length() == args.optInt("max", 50)) break;
            matches.put(Screen.json(node, node.text).put("text", node.text).put("desc", node.desc).put("hint", node.hint)
                    .put("res_id", node.shortRes()).put("editable", node.editable).put("clickable", node.target() != null));
        }
        check();
        return new JSONObject().put("package", shot.pkg).put("count", found.size()).put("matches", matches);
    }

    private JSONObject waitFor(JSONObject args) throws Fail, JSONException {
        Selector selector = Selector.present(args) ? Selector.of(args) : null;
        if (selector != null) {
            selector.exact = args.optBoolean("exact");
            // 방금 입력한 글자와 헷갈리지 않게, 글만 적었으면 입력 칸은 뺀다.
            if (selector.hint == null && selector.res == null && selector.cls == null && selector.editable == null) selector.editable = false;
        }
        Selector gone = args.has("text_gone") ? Selector.of(new JSONObject().put("text", args.getString("text_gone")).put("editable", false)) : null;
        if (gone != null) gone.exact = args.optBoolean("exact");
        String pkg = args.has("package") ? args.getString("package") : null;
        if (selector == null && gone == null && pkg == null) throw Fail.args("기다릴 조건이 없습니다");

        long deadline = SystemClock.uptimeMillis() + args.optInt("timeout_ms", 5000);
        JSONObject result = new JSONObject();
        while (true) {
            Screen.Snapshot shot = screen.take();
            List<Node> found = selector == null ? null : selector.find(shot.nodes);
            boolean matched = (found == null || !found.isEmpty()) && (gone == null || gone.find(shot.nodes).isEmpty())
                    && (pkg == null || pkg.equals(shot.pkg));
            if (matched || SystemClock.uptimeMillis() >= deadline) {
                check();
                result.put("matched", matched);
                if (matched && found != null) result.put("match", Screen.json(found.get(0), found.get(0).text));
                break;
            }
            SystemClock.sleep(150);
            check();
        }
        return after(args, result, null);
    }

    // ---- 그림 ----

    private JSONObject screenshot(JSONObject args) throws Fail, JSONException {
        Rect crop = new Rect(screen.size());
        boolean zoomed = args.has("zoom") || args.has("center_x") || args.has("center_y");
        if (args.has("crop")) {
            if (zoomed) throw Fail.args("crop과 zoom은 함께 쓸 수 없습니다");
            JSONObject box = args.getJSONObject("crop");
            Point from = point(box, box.getInt("x"), box.getInt("y"));
            Point to = point(box, box.getInt("x") + box.getInt("width") - 1, box.getInt("y") + box.getInt("height") - 1);
            crop.set(from.x, from.y, to.x + 1, to.y + 1);
        } else if (zoomed) {
            if (!(args.has("zoom") && args.has("center_x") && args.has("center_y"))) throw Fail.args("center_x, center_y, zoom을 함께 적어 주세요");
            Point center = point(args, args.getInt("center_x"), args.getInt("center_y"));
            Rect source = args.optString("coord_space").equals("screenshot") ? shot(args).picture.crop : screen.size();
            int width = Math.max(1, (int) (source.width() / args.getDouble("zoom")));
            int height = Math.max(1, (int) (source.height() / args.getDouble("zoom")));
            int left = Math.max(source.left, Math.min(center.x - width / 2, source.right - width));
            int top = Math.max(source.top, Math.min(center.y - height / 2, source.bottom - height));
            crop.set(left, top, left + width, top + height);
        }
        if (!crop.intersect(screen.size())) throw Fail.args("화면 밖은 볼 수 없습니다");
        int grid = args.has("grid_step") ? args.getInt("grid_step") : args.optBoolean("grid") ? 0 : -1;
        return capture(crop, args.optInt("max_width", 720), args.optInt("quality", 75), grid);
    }

    private JSONObject capture(Rect crop, int maxWidth, int quality, int grid) throws Fail, JSONException {
        UiAutomation ui = screen.ui();
        String shape = screen.take().shape();
        Bitmap taken = ui.takeScreenshot();
        // 그래픽 메모리에 있는 그림에는 눈금을 그리거나 줄일 수 없다.
        Bitmap bitmap = taken == null ? null : taken.copy(Bitmap.Config.ARGB_8888, false);
        // 찍는 사이에 보호 화면이 떴으면 그림을 버린다.
        check();
        if (bitmap == null) throw new Fail("screenshot_failed", "화면을 찍지 못했습니다. 다시 해 주세요");
        Shot shot = new Shot();
        shot.picture = new Picture(bitmap, crop, maxWidth, quality, grid);
        bitmap.recycle();
        shot.shape = shape;
        shot.rotation = display().getRotation();
        String id = "shot-" + SystemClock.uptimeMillis() / 1000 + "-" + ++shotCount;
        shots.put(id, shot);
        return new JSONObject()
                .put("screenshot", new JSONObject().put("screenshot_id", id).put("width", shot.picture.width).put("height", shot.picture.height)
                        .put("crop", new JSONArray().put(crop.left).put(crop.top).put(crop.right).put(crop.bottom)))
                .put("jpeg_base64", Base64.encodeToString(shot.picture.jpeg, Base64.NO_WRAP));
    }

    private Shot shot(JSONObject args) throws Fail {
        Shot shot = null;
        if (args.has("screenshot_id")) shot = shots.get(args.optString("screenshot_id"));
        else for (Shot last : shots.values()) shot = last;
        if (shot == null || shot.rotation != display().getRotation() || !shot.shape.equals(screen.take().shape())) {
            throw new Fail("stale_screenshot", "그림을 찍은 뒤 화면이 바뀌었습니다. 다시 찍어 주세요");
        }
        return shot;
    }

    /** 그림 위의 좌표면 화면 좌표로 바꾼다. */
    private Point point(JSONObject args, int x, int y) throws Fail {
        Point point = new Point(x, y);
        if (args.optString("coord_space", "screen").equals("screenshot")) {
            Picture picture = shot(args).picture;
            if (x >= picture.width || y >= picture.height) throw new Fail("out_of_bounds", "그림 밖의 좌표입니다");
            point.set(picture.screenX(x), picture.screenY(y));
        }
        if (point.x < 0 || point.y < 0 || point.x >= screen.size().right || point.y >= screen.size().bottom) {
            throw new Fail("out_of_bounds", "화면 밖의 좌표입니다");
        }
        return point;
    }

    // ---- 고르기 ----

    /** node_id나 선택자가 가리키는 하나. 여럿이면 후보를 돌려주고 멈춘다. */
    private Node pick(Screen.Snapshot shot, Selector selector, boolean target) throws Fail, JSONException {
        Set<Node> found = new LinkedHashSet<>();
        for (Node node : selector.find(shot.nodes)) {
            Node reacting = target ? node.target() : null;
            found.add(reacting == null ? node : reacting);
        }
        if (found.isEmpty()) {
            throw new Fail("no_match", "화면에 맞는 요소가 없습니다. 스크롤하거나 조건을 바꿔 주세요")
                    .with("screen", Screen.render(shot, false, true, MAX_NODES));
        }
        if (found.size() > 1) {
            JSONArray candidates = new JSONArray();
            for (Node node : found) {
                if (candidates.length() == 10) break;
                candidates.put(Screen.line(node, node.folded()));
            }
            throw new Fail("ambiguous_selector", "맞는 요소가 여럿입니다. candidates의 번호를 쓰거나 index, within으로 좁혀 주세요")
                    .with("candidates", candidates);
        }
        return found.iterator().next();
    }

    /** 요소의 한가운데. 다른 창이 가리고 있으면 멈춘다. */
    private Point center(Screen.Snapshot shot, Node node) throws Fail {
        Point point = new Point(Math.max(0, Math.min(node.x(), screen.size().right - 1)), Math.max(0, Math.min(node.y(), screen.size().bottom - 1)));
        for (int i = 0; i < node.window && i < shot.windows.size(); i++) {
            if (shot.windows.get(i).region.contains(point.x, point.y)) throw obscured();
        }
        return point;
    }

    /** 좌표로 누를 때 상태 표시줄이나 떠오른 알림을 잘못 누르지 않게 한다. */
    private void checkPoint(Screen.Snapshot shot, Point point) throws Fail {
        for (Screen.Window window : shot.windows) {
            if (!window.region.contains(point.x, point.y)) continue;
            if (window.bar) throw obscured();
            return;
        }
    }

    private static Fail obscured() {
        return new Fail("obscured", "알림이나 다른 창이 그 자리를 가리고 있습니다. 사라진 뒤 다시 해 주세요");
    }

    // ---- 손가락 ----

    private JSONObject click(JSONObject args) throws Fail, JSONException {
        boolean selected = args.has("target") || Selector.present(args), numbered = args.has("node_id"), placed = args.has("x") || args.has("y");
        if ((selected ? 1 : 0) + (numbered ? 1 : 0) + (placed ? 1 : 0) != 1) throw Fail.args("node_id, 선택자, x와 y 중 하나만 적어 주세요");
        boolean hold = args.optBoolean("long_click"), twice = args.optBoolean("double_click");
        if (hold && twice) throw Fail.args("long_click과 double_click은 함께 쓸 수 없습니다");
        UiAutomation ui = screen.ui();
        Input input = new Input(ui);
        JSONObject result = sent();
        String before;
        Point point;
        Node node = null;
        if (placed) {
            if (!args.has("x") || !args.has("y")) throw Fail.args("x와 y를 함께 적어 주세요");
            point = point(args, args.getInt("x"), args.getInt("y"));
            Screen.Snapshot shot = screen.take();
            checkPoint(shot, point);
            before = shot.pkg;
        } else {
            Screen.Snapshot shot = screen.take();
            if (selected) {
                node = pick(shot, Selector.of(args.has("target") ? args.getJSONObject("target") : args), true);
            } else {
                node = screen.resolve(shot, args.getInt("node_id"));
                if (node.target() != null) node = node.target();
            }
            if (!node.enabled) throw new Fail("node_disabled", "지금은 누를 수 없는 단추입니다");
            point = center(shot, node);
            if (node.inWeb() && node.cover(shot.nodes, point.x, point.y) != null) {
                throw new Fail("obscured", "다른 단추가 그 자리를 가리고 있습니다. 조금 스크롤한 뒤 다시 해 주세요");
            }
            before = shot.pkg;
            result.put("clicked", Screen.line(node, node.folded()));
        }
        if (twice) {
            input.tap(point.x, point.y, 0);
            SystemClock.sleep(80);
            input.tap(point.x, point.y, 0);
        } else if (node == null || !act(node, hold)) {
            input.tap(point.x, point.y, hold ? LONG_PRESS_MS : 0);
        }
        return after(args, result, before);
    }

    /** 앱에 직접 누름을 전한다. 앱이 받지 않으면 false이고, 그때만 손가락으로 누른다. */
    private static boolean act(Node node, boolean hold) throws Fail {
        // 웹 화면은 눌렀다고 답하고도 아무 일도 하지 않을 때가 있다.
        if (node.inWeb() || (hold ? !node.longClickable : !node.clickable)) return false;
        long start = SystemClock.uptimeMillis();
        if (node.info.performAction(hold ? AccessibilityNodeInfo.ACTION_LONG_CLICK : AccessibilityNodeInfo.ACTION_CLICK)) return true;
        if (SystemClock.uptimeMillis() - start < 2000) return false;
        // 앱이 늦게 처리했을 수 있어 다시 누르지 않는다.
        throw new Fail("app_slow", "앱이 늦게 답해 눌렸는지 알 수 없습니다. 화면을 확인해 주세요").unknown();
    }

    private JSONObject drag(JSONObject args) throws Fail, JSONException {
        UiAutomation ui = screen.ui();
        Screen.Snapshot shot = screen.take();
        Point from = end(shot, args, "from", "x1", "y1"), to = end(shot, args, "to", "x2", "y2");
        new Input(ui).swipe(from.x, from.y, to.x, to.y, args.optInt("hold_ms", 500), args.optInt("duration_ms", 500), 100);
        return after(args, sent(), shot.pkg);
    }

    private Point end(Screen.Snapshot shot, JSONObject args, String name, String x, String y) throws Fail, JSONException {
        boolean numbered = args.has(name + "_node_id"), selected = args.has(name), placed = args.has(x) && args.has(y);
        if ((numbered ? 1 : 0) + (selected ? 1 : 0) + (placed ? 1 : 0) != 1) {
            throw Fail.args(String.format("%s_node_id, %s, %s와 %s 중 하나만 적어 주세요", name, name, x, y));
        }
        if (placed) {
            Point point = point(args, args.getInt(x), args.getInt(y));
            checkPoint(shot, point);
            return point;
        }
        Node node = numbered ? screen.resolve(shot, args.getInt(name + "_node_id")) : pick(shot, Selector.of(args.getJSONObject(name)), false);
        return center(shot, node);
    }

    private JSONObject pinch(JSONObject args) throws Fail, JSONException {
        double scale = args.getDouble("scale");
        if (scale == 1) throw Fail.args("scale은 1이 아니어야 합니다");
        UiAutomation ui = screen.ui();
        Screen.Snapshot shot = screen.take();
        Rect area = new Rect(screen.size());
        Point center = new Point(area.centerX(), area.centerY());
        if (args.has("node_id")) {
            if (args.has("center_x") || args.has("center_y")) throw Fail.args("node_id와 center_x, center_y는 함께 쓸 수 없습니다");
            Node node = screen.resolve(shot, args.getInt("node_id"));
            center = center(shot, node);
            area.set(node.left, node.top, node.right, node.bottom);
        } else if (args.has("center_x") || args.has("center_y")) {
            if (!args.has("center_x") || !args.has("center_y")) throw Fail.args("center_x와 center_y를 함께 적어 주세요");
            center = point(args, args.getInt("center_x"), args.getInt("center_y"));
        }
        checkPoint(shot, center);
        // 두 손가락이 화면을 벗어나지 않는 가장 넓은 간격.
        float half = Math.min(Math.min(center.x - area.left, area.right - center.x), Math.min(center.y - area.top, area.bottom - center.y));
        float wide = half * 2 * 0.9f, narrow = Math.max(60, (float) (wide / Math.max(scale, 1 / scale)));
        if (wide < 120) throw new Fail("out_of_bounds", "가장자리와 너무 가까워 두 손가락을 벌릴 수 없습니다");
        new Input(ui).pinch(center.x, center.y, scale > 1 ? narrow : wide, scale > 1 ? wide : narrow, args.optInt("duration_ms", 400));
        return after(args, sent(), shot.pkg);
    }

    private JSONObject scroll(JSONObject args) throws Fail, JSONException {
        boolean swipe = args.has("x1") || args.has("y1") || args.has("x2") || args.has("y2");
        UiAutomation ui = screen.ui();
        Screen.Snapshot shot = screen.take();
        String before = shot.pkg;
        if (swipe) {
            if (args.has("direction") || args.has("node_id") || args.has("until_text")) throw Fail.args("좌표로 밀 때는 direction, node_id, until_text를 쓸 수 없습니다");
            for (String key : new String[]{"x1", "y1", "x2", "y2"}) if (!args.has(key)) throw Fail.args("x1, y1, x2, y2를 모두 적어 주세요");
            Point from = point(args, args.getInt("x1"), args.getInt("y1")), to = point(args, args.getInt("x2"), args.getInt("y2"));
            checkPoint(shot, from);
            new Input(ui).swipe(from.x, from.y, to.x, to.y, 0, args.optInt("duration_ms", 300), 0);
            return after(args, sent(), before);
        }
        String direction = args.optString("direction", "down");
        Node area = args.has("node_id") ? screen.resolve(shot, args.getInt("node_id")) : scrollable(shot.nodes, direction);
        if (!area.scrollable) throw new Fail("not_scrollable", "스크롤할 수 없는 요소입니다");
        if (!args.has("until_text")) {
            if (args.has("max_scrolls") || args.has("exact")) throw Fail.args("max_scrolls와 exact는 until_text와 함께 씁니다");
            if (!move(area, direction)) throw new Fail("reached_end", "더 스크롤할 곳이 없습니다");
            return after(args, sent(), before);
        }
        Selector wanted = Selector.of(new JSONObject().put("text", args.getString("until_text")).put("editable", false));
        wanted.exact = args.optBoolean("exact");
        JSONObject result = new JSONObject();
        int scrolls = 0, most = args.optInt("max_scrolls", 8);
        while (true) {
            List<Node> found = wanted.find(shot.nodes);
            if (!found.isEmpty() && scrolls > 0) {
                // 아직 미끄러지는 중일 수 있다. 멈춘 자리에서 다시 찾는다.
                screen.settle("normal");
                check();
                shot = screen.take();
                found = wanted.find(shot.nodes);
            }
            if (!found.isEmpty()) {
                result.put("found", true).put("match", Screen.json(found.get(0), found.get(0).text));
                break;
            }
            result.put("found", false);
            if (scrolls == most) {
                result.put("stopped_by", "max_scrolls");
                break;
            }
            if (!move(area, direction)) {
                result.put("stopped_by", "end");
                break;
            }
            scrolls++;
            result.put("outcome", "sent");
            screen.settle("fast");
            check();
            shot = screen.take();
            if (!shot.pkg.equals(before)) {
                result.put("stopped_by", "app_changed");
                break;
            }
            area = moved(shot, area, direction);
        }
        return after(args, result.put("scrolls", scrolls).put("outcome", scrolls > 0 ? "sent" : "not_sent"), before);
    }

    /** 가장 넓은 스크롤 영역. 좌우로만 움직이는 탭 같은 것은 방향이 맞을 때만 고른다. */
    private static Node scrollable(List<Node> nodes, String direction) throws Fail {
        Node widest = null;
        long most = 0;
        for (Node node : nodes) {
            if (!node.scrollable || !canMove(node, direction)) continue;
            long area = (long) (node.right - node.left) * (node.bottom - node.top);
            // 겹쳐 있으면 안쪽이 실제 목록이다.
            if (area * 10 >= most * 9) {
                widest = node;
                most = Math.max(area, most);
            }
        }
        if (widest != null) return widest;
        for (Node node : nodes) if (node.scrollable) throw new Fail("reached_end", "그 방향으로 더 스크롤할 곳이 없습니다");
        throw new Fail("not_scrollable", "이 화면에는 스크롤할 곳이 없습니다. 필요하면 좌표로 밀어 주세요");
    }

    private static Node moved(Screen.Snapshot shot, Node area, String direction) throws Fail {
        for (Node node : shot.nodes) {
            if (node.scrollable && node.cls.equals(area.cls) && node.res.equals(area.res) && node.left == area.left && node.top == area.top) return node;
        }
        return scrollable(shot.nodes, direction);
    }

    private static AccessibilityAction exactAction(String direction) {
        return switch (direction) {
            case "up" -> AccessibilityAction.ACTION_SCROLL_UP;
            case "left" -> AccessibilityAction.ACTION_SCROLL_LEFT;
            case "right" -> AccessibilityAction.ACTION_SCROLL_RIGHT;
            default -> AccessibilityAction.ACTION_SCROLL_DOWN;
        };
    }

    private static boolean backwards(String direction) {
        return direction.equals("up") || direction.equals("left");
    }

    private static boolean canMove(Node node, String direction) {
        List<AccessibilityAction> actions = node.info.getActionList();
        boolean exact = false;
        for (AccessibilityAction action : new AccessibilityAction[]{AccessibilityAction.ACTION_SCROLL_UP, AccessibilityAction.ACTION_SCROLL_DOWN,
                AccessibilityAction.ACTION_SCROLL_LEFT, AccessibilityAction.ACTION_SCROLL_RIGHT}) {
            exact |= actions.contains(action);
        }
        if (exact) return actions.contains(exactAction(direction));
        return actions.contains(backwards(direction) ? AccessibilityAction.ACTION_SCROLL_BACKWARD : AccessibilityAction.ACTION_SCROLL_FORWARD);
    }

    private static boolean move(Node area, String direction) {
        if (!canMove(area, direction)) return false;
        AccessibilityAction exact = exactAction(direction);
        if (area.info.getActionList().contains(exact)) return area.info.performAction(exact.getId());
        return area.info.performAction(backwards(direction)
                ? AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD : AccessibilityNodeInfo.ACTION_SCROLL_FORWARD);
    }

    // ---- 목록 ----

    private JSONObject readList(JSONObject args) throws Fail, JSONException {
        String direction = args.optString("direction", "down"), settle = args.optString("settle", "fast");
        int maxItems = args.optInt("max_items", 100), maxScrolls = args.optInt("max_scrolls", 10);
        Selector stop = null;
        if (args.has("stop_on_text")) {
            stop = Selector.of(new JSONObject().put("text", args.getString("stop_on_text")));
            stop.exact = args.optBoolean("exact");
        } else if (args.has("exact")) {
            throw Fail.args("exact는 stop_on_text와 함께 씁니다");
        }
        Selector stopRegex = args.has("stop_regex") ? Selector.of(new JSONObject().put("text_regex", args.getString("stop_regex"))) : null;
        Selector header = args.has("group_selector") ? Selector.container(args.get("group_selector")) : null;
        Selector within = args.has("within") ? Selector.container(args.get("within")) : null;

        screen.settle(settle);
        Screen.Snapshot shot = screen.take();
        String app = shot.pkg;
        Node list = list(shot, within, direction);
        Rows rows = new Rows();
        boolean up = direction.equals("up");
        int scrolls = 0, unchanged = 0;
        String stopped, error = null, group = null;
        long deadline = SystemClock.uptimeMillis() + 45_000;
        while (true) {
            List<Node> inside = new ArrayList<>();
            list.each(inside::add);
            List<Rows.Row> page = page(list, inside, args.optString("item_res_id", null), header, group);
            if (!up) for (Rows.Row row : page) if (row.group != null) group = row.group;
            int added = rows.merge(up ? Rows.reversed(page) : page);
            unchanged = added == 0 ? unchanged + 1 : 0;
            if (stop != null && !stop.find(inside).isEmpty() || stopRegex != null && !stopRegex.find(inside).isEmpty()) stopped = "stop";
            else if (rows.all.size() >= maxItems) stopped = "max_items";
            else if (unchanged >= 2) stopped = rows.all.isEmpty() ? "no_progress" : "end";
            else if (scrolls >= maxScrolls) stopped = "max_scrolls";
            else if (SystemClock.uptimeMillis() > deadline) stopped = "budget";
            else if (!move(list, direction)) stopped = "end";
            else stopped = null;
            if (stopped != null) break;
            scrolls++;
            screen.settle(settle);
            try {
                check();
            } catch (Fail fail) {
                stopped = "guard";
                error = fail.code;
                break;
            }
            shot = screen.take();
            if (!shot.pkg.equals(app)) {
                stopped = "app_changed";
                break;
            }
            list = moved(shot, list, direction);
        }
        List<Rows.Row> all = rows.all.size() > maxItems ? rows.all.subList(0, maxItems) : rows.all;
        JSONArray items = new JSONArray();
        for (Rows.Row row : up ? Rows.reversed(all) : all) {
            JSONObject item = new JSONObject().put("text", row.text);
            if (!row.node.shortRes().isEmpty()) item.put("res_id", row.node.shortRes());
            if (row.group != null) item.put("group", row.group);
            items.put(item);
        }
        JSONObject result = new JSONObject().put("items", items).put("count", items.length()).put("scrolls", scrolls).put("package", app)
                .put("reached_end", stopped.equals("end")).put("stopped_by", stopped)
                .put("truncated", stopped.equals("max_items") || stopped.equals("max_scrolls") || stopped.equals("budget"))
                .put("outcome", scrolls > 0 ? "sent" : "not_sent");
        if (error != null) return result.put("error_code", error);
        check();
        if (!args.optBoolean("return_tree")) return result;
        return after(args, result, app);
    }

    private static Node list(Screen.Snapshot shot, Selector within, String direction) throws Fail {
        if (within != null) {
            for (Node found : within.find(shot.nodes)) {
                List<Node> inside = new ArrayList<>();
                found.each(inside::add);
                for (Node node : inside) if (node.scrollable) return node;
                for (Node node = found; node != null; node = node.parent) if (node.scrollable) return node;
            }
            throw new Fail("no_match", "within에 맞는 목록이 없습니다");
        }
        Node widest = null;
        long most = 0;
        for (Node node : shot.nodes) {
            long area = (long) (node.right - node.left) * (node.bottom - node.top);
            if (node.scrollable && area * 10 >= most * 9) {
                widest = node;
                most = Math.max(area, most);
            }
        }
        if (widest == null) throw new Fail("not_scrollable", "이 화면에는 목록이 없습니다");
        return widest;
    }

    private static List<Rows.Row> page(Node list, List<Node> inside, String itemRes, Selector header, String group) throws Fail {
        List<Node> items = new ArrayList<>();
        if (itemRes != null) {
            String res = itemRes.startsWith("#") ? itemRes.substring(1) : itemRes;
            for (Node node : inside) if (res.equals(node.res) || res.equals(node.shortRes())) items.add(node);
        } else {
            Node parent = list;
            // 목록을 한 겹 더 감싼 화면이 많다.
            while (parent.children.size() == 1 && !parent.children.get(0).children.isEmpty()) parent = parent.children.get(0);
            items.addAll(parent.children);
        }
        List<Node> headers = header == null ? List.of() : header.find(inside);
        items.sort(Node.READING_ORDER);
        List<Rows.Row> rows = new ArrayList<>();
        for (Node item : items) {
            String text = item.allText();
            if (text.isEmpty()) continue;
            String own = group;
            boolean title = false;
            for (Node node : headers) {
                if (node.top <= item.top) own = node.allText();
                title |= text.equals(node.allText()) && node.top >= item.top && node.bottom <= item.bottom;
            }
            if (!title) rows.add(new Rows.Row(item, text, own));
        }
        return rows;
    }

    // ---- 글자 ----

    private JSONObject type(JSONObject args) throws Fail, JSONException {
        boolean submit = args.optBoolean("submit"), append = args.optBoolean("append"), hasText = args.has("text");
        if (!hasText && !submit) throw Fail.args("text를 적어 주세요");
        if (args.has("node_id") && args.has("target")) throw Fail.args("node_id와 target 중 하나만 적어 주세요");
        UiAutomation ui = screen.ui();
        Input input = new Input(ui);
        Screen.Snapshot shot = screen.take();
        Node field = field(shot, args);
        if (field == null) return paste(args, input, shot);
        if (!field.enabled) throw new Fail("node_disabled", "지금은 입력할 수 없는 칸입니다");
        if (!field.focused) {
            Point point = center(shot, field);
            if (!field.info.performAction(AccessibilityNodeInfo.ACTION_FOCUS)) input.tap(point.x, point.y, 0);
        }
        JSONObject result = sent();
        boolean matches = true;
        if (hasText) {
            if (append && field.password) throw new Fail("append_unsupported", "비밀번호 칸에는 이어 쓸 수 없습니다");
            String text = args.getString("text"), whole = append ? field.text + text : text;
            if (!field.password && !field.text.isEmpty()) result.put("value_before", field.text);
            Bundle bundle = new Bundle();
            bundle.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, whole);
            if (!field.info.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, bundle)) {
                throw new Fail("not_editable", "이 칸은 글을 직접 받지 않습니다. 칸을 누른 뒤 ime_fallback으로 해 주세요");
            }
            Node now = null;
            for (int i = 0; i < 10; i++) {
                SystemClock.sleep(50);
                now = Screen.refresh(field);
                if (now == null || field.password || now.text.equals(whole)) break;
            }
            matches = now != null && (field.password || now.text.equals(whole));
            if (now != null && !field.password) result.put("value", now.text);
            result.put("value_matches", matches);
        }
        if (submit) {
            if (!matches) result.put("submit_sent", false).put("submit_reason", "value_mismatch");
            else submit(field, input, result);
        }
        return after(args, result, shot.pkg);
    }

    /** 입력할 칸. 화면에 입력 칸이 드러나지 않는 앱에서 ime_fallback을 쓰면 null. */
    private Node field(Screen.Snapshot shot, JSONObject args) throws Fail, JSONException {
        if (args.has("node_id")) return editable(screen.resolve(shot, args.getInt("node_id")));
        if (args.has("target")) {
            JSONObject target = args.getJSONObject("target");
            Selector selector = Selector.of(target);
            if (selector.editable == null) selector.editable = true;
            return pick(shot, selector, false);
        }
        List<Node> fields = new ArrayList<>(), focused = new ArrayList<>();
        for (Node node : shot.nodes) {
            if (node.editable) fields.add(node);
            if (node.editable && node.focused) focused.add(node);
        }
        if (focused.size() == 1) return focused.get(0);
        if (args.optBoolean("ime_fallback") && fields.isEmpty()) return null;
        JSONArray candidates = new JSONArray();
        for (Node node : fields) candidates.put(Screen.line(node, node.text));
        throw new Fail("no_focused_field", fields.isEmpty()
                ? "입력 칸이 보이지 않습니다. 칸을 누른 뒤 다시 하거나 ime_fallback을 써 주세요"
                : "어느 칸인지 정해 주세요. candidates의 번호를 쓸 수 있습니다").with("candidates", candidates);
    }

    private static Node editable(Node node) throws Fail {
        if (!node.editable) throw new Fail("not_editable", "입력 칸이 아닙니다");
        return node;
    }

    private static void submit(Node field, Input input, JSONObject result) throws Fail, JSONException {
        Node now = Screen.refresh(field);
        AccessibilityAction enter = AccessibilityAction.ACTION_IME_ENTER;
        boolean sent = now != null && now.info.getActionList().contains(enter) && now.info.performAction(enter.getId());
        if (!sent && now != null && !now.info.isMultiLine()) {
            input.key(KeyEvent.KEYCODE_ENTER, 0);
            sent = true;
        }
        result.put("submit_sent", sent);
        if (!sent) result.put("submit_reason", "no_ime_action").put("hint", "여러 줄을 적는 칸입니다. 보내기 단추를 눌러 주세요");
    }

    /** 입력 칸이 보이지 않는 앱에는 붙여 넣는다. 원래 클립보드는 되돌린다. */
    private JSONObject paste(JSONObject args, Input input, Screen.Snapshot shot) throws Fail, JSONException {
        if (!shot.ime) throw new Fail("no_focused_field", "키보드가 열려 있지 않습니다. 입력할 곳을 먼저 눌러 주세요");
        if (!args.has("text")) throw Fail.args("ime_fallback에는 text가 필요합니다");
        ClipData before = Shell.clipboard();
        Shell.clipboard(ClipData.newPlainText("", args.getString("text")));
        try {
            if (!args.optBoolean("append")) input.key(KeyEvent.KEYCODE_A, KeyEvent.META_CTRL_ON | KeyEvent.META_CTRL_LEFT_ON);
            input.key(KeyEvent.KEYCODE_PASTE, 0);
            SystemClock.sleep(400);
        } finally {
            Shell.clipboard(before == null ? ClipData.newPlainText("", "") : before);
        }
        JSONObject result = sent().put("ime_unverified", true).put("hint", "들어간 글을 확인할 수 없습니다. 그림으로 확인해 주세요");
        if (args.optBoolean("submit")) {
            input.key(KeyEvent.KEYCODE_ENTER, 0);
            result.put("submit_sent", true);
        }
        return after(args, result, shot.pkg);
    }

    private JSONObject key(JSONObject args) throws Fail, JSONException {
        String name = args.getString("key");
        int repeat = args.optInt("repeat", 1), code = Input.keyCode(name);
        boolean all = name.equals("select_all");
        if (all && repeat > 1) throw Fail.args("select_all은 반복할 수 없습니다");
        Input input = new Input(screen.ui());
        String before = screen.take().pkg;
        for (int i = 0; i < repeat; i++) input.key(code, all ? KeyEvent.META_CTRL_ON | KeyEvent.META_CTRL_LEFT_ON : 0);
        return after(args, sent().put("sent_count", repeat), before);
    }

    private JSONObject clipboard(JSONObject args) throws Fail, JSONException {
        if (args.getString("action").equals("write")) {
            if (!args.has("text")) throw Fail.args("쓸 text를 적어 주세요");
            Shell.clipboard(ClipData.newPlainText("", args.getString("text")));
            return sent();
        }
        ClipData clip = Shell.clipboard();
        if (clip == null || clip.getItemCount() == 0) return new JSONObject().put("text", "").put("empty", true);
        android.os.PersistableBundle extras = clip.getDescription().getExtras();
        if (extras != null && extras.getBoolean("android.content.extra.IS_SENSITIVE")) {
            throw new Fail("clipboard_protected", "앱이 민감하다고 표시한 내용이라 읽지 않았습니다");
        }
        CharSequence text = clip.getItemAt(0).getText();
        return new JSONObject().put("text", text == null ? "" : text.toString()).put("empty", text == null);
    }

    // ---- 앱과 시스템 ----

    private static final class App {
        String name, pkg, component;
    }

    private List<App> launchable() {
        PackageManager packages = context.getPackageManager();
        Map<String, App> apps = new java.util.TreeMap<>();
        for (ResolveInfo info : packages.queryIntentActivities(new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)) {
            App app = new App();
            app.name = info.loadLabel(packages).toString();
            app.pkg = info.activityInfo.packageName;
            app.component = app.pkg + "/" + info.activityInfo.name;
            apps.put(app.name + app.component, app);
        }
        return new ArrayList<>(apps.values());
    }

    private JSONArray apps(String query) throws JSONException {
        String wanted = Selector.norm(query);
        JSONArray list = new JSONArray();
        for (App app : launchable()) {
            if (!Selector.norm(app.name).contains(wanted) && !app.pkg.toLowerCase(Locale.ROOT).contains(wanted)) continue;
            JSONObject json = new JSONObject().put("name", app.name).put("package", app.pkg);
            if (Guard.isProtected(app.pkg) || app.pkg.equals(Guard.SHUUNG)) json.put("protected", true);
            list.put(json);
        }
        return list;
    }

    private JSONObject openApp(JSONObject args) throws Fail, JSONException {
        String wanted = args.getString("app"), name = Selector.norm(wanted);
        Map<String, App> exactly = new LinkedHashMap<>(), partly = new LinkedHashMap<>();
        for (App app : launchable()) {
            if (app.pkg.equals(wanted) || Selector.norm(app.name).equals(name)) exactly.putIfAbsent(app.pkg, app);
            else if (!name.isEmpty() && Selector.norm(app.name).contains(name)) partly.putIfAbsent(app.pkg, app);
        }
        Map<String, App> found = exactly.isEmpty() ? partly : exactly;
        if (found.isEmpty()) throw new Fail("app_not_found", "그런 앱이 없습니다. phone_list_apps로 확인해 주세요");
        if (found.size() > 1) {
            JSONArray candidates = new JSONArray();
            for (App app : found.values()) candidates.put(app.name + " (" + app.pkg + ")");
            throw new Fail("ambiguous_app", "이름이 비슷한 앱이 여럿입니다. 패키지 이름으로 정해 주세요").with("candidates", candidates);
        }
        App app = found.values().iterator().next();
        Guard.checkApp(app.pkg);
        unlock();
        check();
        String before = screen.take().pkg;
        String answer = Shell.run("am", "start", "-a", Intent.ACTION_MAIN, "-c", Intent.CATEGORY_LAUNCHER, "-f", "0x10200000", "-n", app.component);
        if (answer.contains("Error")) throw new Fail("launch_failed", "앱을 열지 못했습니다");
        return after(args, sent().put("package", app.pkg).put("launched", inFront(app.pkg, args.optInt("timeout_ms", 8000))), before);
    }

    private boolean inFront(String pkg, int timeout) throws Fail {
        long deadline = SystemClock.uptimeMillis() + timeout;
        while (true) {
            if (pkg.equals(screen.take().pkg)) return true;
            if (SystemClock.uptimeMillis() >= deadline) return false;
            SystemClock.sleep(100);
        }
    }

    private JSONObject openUrl(JSONObject args) throws Fail, JSONException {
        Uri uri = Uri.parse(args.getString("url"));
        checkScheme(uri.getScheme(), args.optBoolean("allow_deep_link"));
        String wanted = args.has("wait_package") ? args.getString("wait_package") : null;
        if (args.has("timeout_ms") && wanted == null) throw Fail.args("timeout_ms는 wait_package와 함께 씁니다");
        ResolveInfo handler = context.getPackageManager().resolveActivity(new Intent(Intent.ACTION_VIEW, uri).addCategory(Intent.CATEGORY_BROWSABLE), 0);
        if (handler != null) Guard.checkApp(handler.activityInfo.packageName);
        if (wanted != null) Guard.checkApp(wanted);
        unlock();
        check();
        String before = screen.take().pkg;
        String answer = Shell.run("am", "start", "-a", Intent.ACTION_VIEW, "-c", Intent.CATEGORY_BROWSABLE, "-d", uri.toString());
        if (answer.contains("Error")) throw new Fail("launch_failed", "이 주소를 열 수 있는 앱이 없습니다");
        JSONObject result = sent();
        if (wanted != null) result.put("launched", inFront(wanted, args.optInt("timeout_ms", 8000)));
        else SystemClock.sleep(500);
        return after(args, result, before);
    }

    static void checkScheme(String scheme, boolean deepLink) throws Fail {
        String name = scheme == null ? "" : scheme.toLowerCase(Locale.ROOT);
        if (name.equals("http") || name.equals("https")) return;
        if (name.isEmpty() || Set.of("intent", "file", "content", "javascript", "data", "android-app").contains(name)) {
            throw Fail.args("http나 https 주소만 열 수 있습니다");
        }
        if (!deepLink) throw Fail.args("앱 주소를 열려면 allow_deep_link를 켜 주세요");
    }

    /** 화면을 켜고, 비밀번호 없이 풀 수 있는 잠금이면 연다. */
    private void unlock() throws Fail {
        if (!awake()) new Input(screen.ui()).key(KeyEvent.KEYCODE_WAKEUP, 0);
        for (int i = 0; i < 20 && !awake(); i++) SystemClock.sleep(50);
        if (keyguard().isKeyguardLocked() && !keyguard().isDeviceLocked()) {
            Shell.run("wm", "dismiss-keyguard");
            for (int i = 0; i < 30 && keyguard().isKeyguardLocked(); i++) SystemClock.sleep(100);
        }
    }

    private JSONObject globalAction(JSONObject args) throws Fail, JSONException {
        String action = args.getString("action");
        if (action.equals("wake")) {
            unlock();
            checkLock();
            return after(args, sent(), null);
        }
        if (action.equals("dismiss_notifications")) {
            // 보호된 알림 때문에 막힌 알림창도 닫을 수 있어야 한다.
            checkLock();
        } else if (!action.equals("home") && !action.equals("lock")) {
            check();
        }
        int code = switch (action) {
            case "back" -> AccessibilityService.GLOBAL_ACTION_BACK;
            case "home" -> AccessibilityService.GLOBAL_ACTION_HOME;
            case "recents" -> AccessibilityService.GLOBAL_ACTION_RECENTS;
            case "notifications" -> AccessibilityService.GLOBAL_ACTION_NOTIFICATIONS;
            case "quick_settings" -> AccessibilityService.GLOBAL_ACTION_QUICK_SETTINGS;
            case "dismiss_notifications" -> AccessibilityService.GLOBAL_ACTION_DISMISS_NOTIFICATION_SHADE;
            case "lock" -> AccessibilityService.GLOBAL_ACTION_LOCK_SCREEN;
            default -> throw Fail.args("모르는 동작입니다: " + action);
        };
        if (!screen.ui().performGlobalAction(code)) throw new Fail("unsupported", "휴대폰이 이 동작을 받지 않았습니다");
        if (action.equals("lock")) {
            SystemClock.sleep(700);
            return sent().put("screen_on", awake()).put("is_locked", keyguard().isKeyguardLocked()).put("credential_required", keyguard().isDeviceLocked());
        }
        // 애니메이션이 시작되기 전에 조용하다고 여기지 않게 한다.
        SystemClock.sleep(300);
        return after(args, sent(), null);
    }

    private JSONObject files(JSONObject args) throws Fail, JSONException {
        return switch (args.getString("action")) {
            case "write" -> Files.write(args);
            case "list" -> Files.list(args.optString("query"), args.optInt("limit", 20));
            default -> Files.get(args.getString("filename"));
        };
    }

    // ---- 알림 ----

    private Bundle ask(String method, Bundle args) throws Fail {
        Bundle answer = Shell.ask(method, args);
        String error = answer.getString("error");
        if (error == null) return answer;
        Fail fail = new Fail(error, answer.getString("hint", ""));
        throw answer.getBoolean("unknown") ? fail.unknown() : fail;
    }

    private JSONObject notifications(JSONObject args) throws Fail, JSONException {
        JSONArray all = new JSONArray(ask("list", new Bundle()).getString("notifications", "[]")), shown = new JSONArray();
        noticeApps.clear();
        String wanted = args.optString("package_filter");
        int hidden = 0;
        for (int i = 0; i < all.length(); i++) {
            JSONObject notice = all.getJSONObject(i);
            String pkg = notice.getString("package");
            if (!wanted.isEmpty() && !pkg.contains(wanted)) continue;
            if (Guard.isProtected(pkg)) {
                hidden++;
                continue;
            }
            if (args.optBoolean("only_replyable") && !notice.has("reply_key")) continue;
            if (shown.length() == args.optInt("limit", 30)) break;
            if (notice.has("reply_key")) noticeApps.put(notice.getString("reply_key"), pkg);
            JSONArray actions = notice.optJSONArray("actions");
            for (int j = 0; actions != null && j < actions.length(); j++) noticeApps.put(actions.getJSONObject(j).getString("action_key"), pkg);
            shown.put(notice);
        }
        return new JSONObject().put("notifications", shown).put("hidden_protected", hidden);
    }

    private void checkNotice(String key) throws Fail {
        String pkg = noticeApps.get(key);
        if (pkg == null) throw new Fail("notification_gone", "이 알림 열쇠를 더 쓸 수 없습니다. phone_notifications로 다시 읽어 주세요");
        Guard.checkApp(pkg);
    }

    private JSONObject reply(JSONObject args) throws Fail, JSONException {
        String key = args.getString("reply_key");
        checkNotice(key);
        Bundle request = new Bundle();
        request.putString("key", key);
        request.putString("message", args.getString("message"));
        request.putBoolean("allow_duplicate", args.optBoolean("allow_duplicate"));
        return sent().put("app_acknowledged", ask("reply", request).getBoolean("acknowledged"));
    }

    private JSONObject noticeAction(JSONObject args) throws Fail, JSONException {
        String key = args.getString("action_key");
        checkNotice(key);
        String before = screen.take().pkg;
        Bundle request = new Bundle();
        request.putString("key", key);
        ask("action", request);
        SystemClock.sleep(300);
        return after(args, sent(), before);
    }
}
