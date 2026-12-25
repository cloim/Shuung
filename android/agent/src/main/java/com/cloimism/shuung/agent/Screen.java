package com.cloimism.shuung.agent;

import android.accessibilityservice.AccessibilityServiceInfo;
import android.annotation.SuppressLint;
import android.app.UiAutomation;
import android.graphics.Rect;
import android.graphics.Region;
import android.os.Build;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeoutException;

/** 화면을 읽는 연결과, 읽은 요소에 붙인 번호. */
@SuppressLint({"PrivateApi", "BlockedPrivateApi", "SoonBlockedPrivateApi"})
final class Screen {
    /** 다른 접근성 서비스를 끊지 않는다. */
    private static final int DONT_SUPPRESS_ACCESSIBILITY_SERVICES = 1;
    private static final String SYSTEM_UI = "com.android.systemui";
    private static final int REMEMBERED = 5000;

    static final class Window {
        String pkg = "", title = "";
        Rect bounds = new Rect();
        Region region = new Region();
        boolean active, system;
        /** 상태 표시줄, 내비게이션 바처럼 내용을 읽지 않는 창. */
        boolean bar;
    }

    static final class Snapshot {
        final List<Window> windows = new ArrayList<>();
        final List<Node> roots = new ArrayList<>();
        final List<Node> nodes = new ArrayList<>();
        String pkg = "";
        boolean ime;

        /** 창의 종류와 자리가 그대로인지 비교하는 값. */
        String shape() {
            StringBuilder shape = new StringBuilder(pkg);
            for (Window window : windows) if (!window.bar) shape.append('|').append(window.pkg).append(window.bounds.toShortString());
            return shape.toString();
        }
    }

    private final Rect size = new Rect();
    private UiAutomation ui;
    private int nextId = 1000;
    /** 최근에 알려 준 요소. 연결을 다시 맺어도 같은 요소를 찾을 수 있게 값을 남긴다. */
    private final Map<Integer, Node> known = new LinkedHashMap<>() {
        @Override
        protected boolean removeEldestEntry(Map.Entry<Integer, Node> eldest) {
            return size() > REMEMBERED;
        }
    };

    UiAutomation ui() throws Fail {
        if (ui != null) return ui;
        HandlerThread thread = new HandlerThread("ui");
        thread.start();
        try {
            Object connection = Class.forName("android.app.UiAutomationConnection").getDeclaredConstructor().newInstance();
            Constructor<UiAutomation> create = UiAutomation.class
                    .getDeclaredConstructor(Looper.class, Class.forName("android.app.IUiAutomationConnection"));
            create.setAccessible(true);
            UiAutomation next = create.newInstance(thread.getLooper(), connection);
            Method connect = UiAutomation.class.getDeclaredMethod("connect", int.class);
            connect.setAccessible(true);
            connect.invoke(next, DONT_SUPPRESS_ACCESSIBILITY_SERVICES);
            AccessibilityServiceInfo info = next.getServiceInfo();
            info.flags |= AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS | AccessibilityServiceInfo.FLAG_REPORT_VIEW_IDS;
            next.setServiceInfo(info);
            ui = next;
        } catch (InvocationTargetException busy) {
            thread.quitSafely();
            throw new Fail("busy", "다른 에이전트나 화면 자동화 도구가 이 휴대폰을 쓰고 있습니다. 30초 뒤 다시 해 주세요");
        } catch (ReflectiveOperationException missing) {
            thread.quitSafely();
            throw new Fail("unsupported", "이 Android 버전의 화면은 읽을 수 없습니다: " + missing);
        }
        // 연결 직후에는 창 목록이 덜 채워져 있다.
        for (int i = 0; i < 40 && ui.getRootInActiveWindow() == null; i++) SystemClock.sleep(50);
        settle("fast");
        return ui;
    }

    boolean held() {
        return ui != null;
    }

    /** 다른 에이전트가 쓸 수 있게 화면 연결을 놓는다. */
    void release() {
        if (ui == null) return;
        try {
            Method disconnect = UiAutomation.class.getDeclaredMethod("disconnect");
            disconnect.setAccessible(true);
            disconnect.invoke(ui);
        } catch (ReflectiveOperationException | IllegalStateException gone) {
            // 이미 끊겼다.
        }
        ui = null;
    }

    /** 화면이 잠잠해질 때까지 기다린다. 계속 움직이는 화면이면 제한 시간만 기다린다. */
    void settle(String how) throws Fail {
        if (how.equals("none")) return;
        boolean fast = how.equals("fast");
        SystemClock.sleep(fast ? 40 : 80);
        try {
            ui().waitForIdle(fast ? 80 : 250, fast ? 700 : 3000);
        } catch (TimeoutException moving) {
            // 움직이는 채로 읽는다.
        }
    }

    Rect size() {
        return size;
    }

    void size(int width, int height) {
        size.set(0, 0, width, height);
    }

    Snapshot take() throws Fail {
        Snapshot shot = new Snapshot();
        nextId = (nextId / 1000 + 1) * 1000;
        String front = "";
        UiAutomation ui = ui();
        // 웹 화면으로 만든 앱은 내용이 바뀐 것을 다 알리지 않아, 비우지 않으면 지난 화면이 읽힌다.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) ui.clearCache();
        for (AccessibilityWindowInfo info : ui.getWindows()) {
            int type = info.getType();
            if (type == AccessibilityWindowInfo.TYPE_INPUT_METHOD) {
                shot.ime = true;
                continue;
            }
            if (type == AccessibilityWindowInfo.TYPE_ACCESSIBILITY_OVERLAY || type == AccessibilityWindowInfo.TYPE_SPLIT_SCREEN_DIVIDER) continue;
            AccessibilityNodeInfo root = info.getRoot();
            Window window = new Window();
            info.getBoundsInScreen(window.bounds);
            info.getRegionInScreen(window.region);
            window.active = info.isActive();
            window.system = type == AccessibilityWindowInfo.TYPE_SYSTEM;
            window.title = info.getTitle() == null ? "" : info.getTitle().toString();
            window.pkg = root == null ? "" : String.valueOf(root.getPackageName());
            window.bar = window.pkg.equals(SYSTEM_UI) && !window.active && window.bounds.height() < size.height() / 4
                    || root == null && window.system;
            shot.windows.add(window);
            if (root == null || window.bar) continue;
            if (window.active) shot.pkg = window.pkg;
            else if (front.isEmpty() && !window.system) front = window.pkg;
            Node node = read(root, null, shot, shot.windows.size() - 1, 0);
            if (node != null) shot.roots.add(node);
        }
        if (shot.pkg.isEmpty()) shot.pkg = front;
        return shot;
    }

    private Node read(AccessibilityNodeInfo info, Node parent, Snapshot shot, int window, int depth) {
        if (info == null || depth > 80 || !info.isVisibleToUser()) return null;
        Node node = values(info);
        node.window = window;
        node.id = nextId++;
        node.huge = (long) (node.right - node.left) * (node.bottom - node.top) * 4 > (long) size.width() * size.height() * 3;
        if (parent != null) parent.add(node);
        shot.nodes.add(node);
        known.put(node.id, node);
        for (int i = 0; i < info.getChildCount(); i++) read(info.getChild(i), node, shot, window, depth + 1);
        return node;
    }

    private static Node values(AccessibilityNodeInfo info) {
        Node node = new Node();
        Rect bounds = new Rect();
        info.getBoundsInScreen(bounds);
        node.left = bounds.left;
        node.top = bounds.top;
        node.right = bounds.right;
        node.bottom = bounds.bottom;
        node.info = info;
        node.cls = string(info.getClassName());
        node.pkg = string(info.getPackageName());
        node.res = string(info.getViewIdResourceName());
        node.desc = string(info.getContentDescription());
        node.hint = string(info.getHintText());
        node.password = info.isPassword();
        // 입력한 비밀번호는 가려진 글자 수도 알리지 않는다.
        node.text = node.password || info.isShowingHintText() ? "" : string(info.getText());
        node.clickable = info.isClickable();
        node.longClickable = info.isLongClickable();
        node.scrollable = info.isScrollable();
        node.editable = info.isEditable();
        node.checkable = info.isCheckable();
        node.checked = info.isChecked();
        node.selected = info.isSelected();
        node.focused = info.isFocused();
        node.enabled = info.isEnabled();
        return node;
    }

    private static String string(CharSequence value) {
        return value == null ? "" : value.toString();
    }

    /**
     * 번호가 가리키던 요소를 지금 화면에서 찾는다. 스크롤해 자리만 옮겨졌으면 이어서 쓰고,
     * 내용이 바뀌었거나 똑같은 것이 여럿이면 거부한다.
     */
    Node resolve(Snapshot shot, int id) throws Fail {
        Node old = known.get(id);
        if (old != null) {
            List<Node> alike = new ArrayList<>();
            for (Node node : shot.nodes) {
                if (!node.alike(old)) continue;
                if (node.samePlace(old)) return node;
                alike.add(node);
            }
            if (alike.size() == 1 && !old.allText().isEmpty()) return alike.get(0);
        }
        throw new Fail("stale_node", "화면이 바뀌어 이 번호를 쓸 수 없습니다. 지금 화면에서 다시 찾아 주세요");
    }

    /** 새로 읽은 값. 사라졌으면 null. */
    static Node refresh(Node node) {
        return node.info.refresh() ? values(node.info) : null;
    }

    // ---- 보여 주기 ----

    static JSONObject json(Node node, String text) throws JSONException {
        JSONObject json = new JSONObject().put("node_id", node.id).put("class", node.shortClass());
        if (!text.isEmpty()) json.put("text", text);
        if (!node.desc.isEmpty()) json.put("desc", node.desc);
        if (!node.hint.isEmpty()) json.put("hint", node.hint);
        if (!node.res.isEmpty()) json.put("res_id", node.shortRes());
        json.put("bounds", new JSONArray().put(node.left).put(node.top).put(node.right).put(node.bottom)).put("enabled", node.enabled);
        if (node.checkable) json.put("checked", node.checked);
        if (node.clickable) json.put("clickable", true);
        if (node.scrollable) json.put("scrollable", true);
        if (node.editable) json.put("editable", true);
        if (node.focused) json.put("focused", true);
        if (node.selected) json.put("selected", true);
        if (node.password) json.put("password", true);
        return json;
    }

    static String line(Node node, String text) {
        StringBuilder line = new StringBuilder("[").append(node.id).append("] ").append(node.shortClass());
        if (!text.isEmpty()) line.append(' ').append(quote(text));
        if (!node.desc.isEmpty() && !text.contains(node.desc)) line.append(" desc=").append(quote(node.desc));
        if (!node.hint.isEmpty()) line.append(" hint=").append(quote(node.hint));
        if (!node.res.isEmpty()) line.append(" #").append(node.shortRes());
        if (node.clickable) line.append(" click");
        else if (node.longClickable) line.append(" longclick");
        if (node.scrollable) line.append(" scroll");
        if (node.editable) line.append(" edit");
        if (node.checkable) line.append(node.checked ? " checked" : " unchecked");
        if (node.selected) line.append(" selected");
        if (node.focused) line.append(" focused");
        if (node.password) line.append(" password");
        if (!node.enabled) line.append(" disabled");
        return line.append(" [").append(node.left).append(',').append(node.top).append(',').append(node.right).append(',')
                .append(node.bottom).append(']').toString();
    }

    private static String quote(String text) {
        String cut = text.length() > 400 ? text.substring(0, 400) + "…" : text;
        return '"' + cut.replace("\\", "\\\\").replace("\"", "\\\"").replace("\r", "").replace("\n", "\\n") + '"';
    }

    /** 보여 줄 요소와 그 글. 누를 수 있는 줄은 안의 글을 한 줄로 모은다. */
    static Map<Node, String> shown(List<Node> roots, boolean onlyInteractive) {
        Map<Node, String> shown = new LinkedHashMap<>();
        for (Node root : roots) show(root, onlyInteractive, false, shown);
        return shown;
    }

    private static void show(Node node, boolean onlyInteractive, boolean folded, Map<Node, String> shown) {
        boolean row = node.clickable || node.longClickable || node.checkable;
        if (node.right > node.left && node.bottom > node.top) {
            if (!onlyInteractive) {
                if (node.interactive() || !node.label().isEmpty() || !node.res.isEmpty()) shown.put(node, node.text);
            } else if (node.interactive()) {
                shown.put(node, row && !node.editable ? node.folded() : node.text);
            } else if (!folded && !node.label().isEmpty()) {
                shown.put(node, node.text);
            }
        }
        for (Node child : node.children) show(child, onlyInteractive, row || folded && !node.interactive(), shown);
    }

    static Object render(Snapshot shot, boolean json, boolean onlyInteractive, int max) throws JSONException {
        Map<Node, String> shown = shown(shot.roots, onlyInteractive);
        boolean truncated = shown.size() > max;
        if (json) {
            JSONArray nodes = new JSONArray();
            for (Map.Entry<Node, String> entry : shown.entrySet()) {
                if (nodes.length() == max) break;
                nodes.put(json(entry.getKey(), entry.getValue()));
            }
            return new JSONObject().put("package", shot.pkg).put("ime_visible", shot.ime).put("truncated", truncated).put("nodes", nodes);
        }
        StringBuilder text = new StringBuilder("screen: package=").append(shot.pkg).append(" ime_visible=").append(shot.ime)
                .append(" truncated=").append(truncated).append(" nodes=").append(shown.size());
        for (Window window : shot.windows) {
            if (window.bar || window.pkg.equals(shot.pkg)) continue;
            text.append("\nwindow: ").append(window.pkg).append(' ').append(window.bounds.toShortString());
        }
        int count = 0;
        for (Map.Entry<Node, String> entry : shown.entrySet()) {
            if (count++ == max) break;
            text.append('\n').append(line(entry.getKey(), entry.getValue()));
        }
        return text.toString();
    }
}
