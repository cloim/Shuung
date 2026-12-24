package com.cloimism.shuung.agent;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.regex.Pattern;

/** 글, 설명, ID 등으로 화면 요소를 고르는 조건. 적은 조건을 모두 만족해야 한다. */
final class Selector {
    static final Set<String> KEYS =
            Set.of("text", "desc", "hint", "text_regex", "res_id", "class", "editable", "clickable", "within", "index");

    String text, desc, hint, res, cls;
    Pattern regex;
    Boolean editable, clickable;
    Selector within;
    int index = -1;
    boolean exact;

    static boolean present(JSONObject args) {
        return KEYS.stream().anyMatch(args::has);
    }

    /** 객체에서 선택자 키만 읽는다. 다른 키는 PC가 이미 검사했다. */
    static Selector of(JSONObject json) throws Fail {
        Selector selector = new Selector();
        selector.text = string(json, "text");
        selector.desc = string(json, "desc");
        selector.hint = string(json, "hint");
        selector.res = string(json, "res_id");
        selector.cls = string(json, "class");
        String regex = string(json, "text_regex");
        if (regex != null) {
            selector.regex = Patterns.of("text_regex", regex);
        }
        if (json.has("editable")) selector.editable = json.optBoolean("editable");
        if (json.has("clickable")) selector.clickable = json.optBoolean("clickable");
        if (json.has("index")) selector.index = json.optInt("index", 0);
        if (json.has("within")) selector.within = container(json.opt("within"));
        if (selector.blank()) throw Fail.args("선택자에 text, desc, res_id 같은 조건이 하나 이상 필요합니다");
        return selector;
    }

    /** within과 group_selector는 글, "#id", 선택자 중 하나로 적는다. */
    static Selector container(Object value) throws Fail {
        if (value instanceof JSONObject) return of((JSONObject) value);
        Selector selector = new Selector();
        String name = String.valueOf(value);
        if (norm(name).isEmpty()) throw Fail.args("빈 글로는 찾을 수 없습니다");
        if (name.startsWith("#")) selector.res = name.substring(1);
        else selector.text = name;
        return selector;
    }

    private static String string(JSONObject json, String key) throws Fail {
        if (!json.has(key)) return null;
        String value = json.optString(key);
        if (norm(value).isEmpty()) throw Fail.args(key + "가 비어 있습니다");
        return value;
    }

    private boolean blank() {
        return text == null && desc == null && hint == null && regex == null && res == null && cls == null
                && editable == null && clickable == null;
    }

    /** 화면 순서로 맞는 요소. 글이 정확히 같은 것이 있으면 일부만 같은 것은 뺀다. */
    List<Node> find(List<Node> nodes) throws Fail {
        List<Node> found = within == null ? pick(nodes) : findWithin(nodes);
        found.sort(Node.READING_ORDER);
        if (index < 0) return found;
        return index < found.size() ? new ArrayList<>(found.subList(index, index + 1)) : new ArrayList<>();
    }

    /** 컨테이너 안에서 찾고, 없으면 그 글이 있는 줄이나 카드로 넓혀 찾는다. */
    private List<Node> findWithin(List<Node> nodes) throws Fail {
        Set<Node> found = new LinkedHashSet<>();
        for (Node anchor : within.find(nodes)) {
            for (Node area = anchor; area != null; area = area.parent) {
                List<Node> inside = new ArrayList<>();
                area.each(inside::add);
                inside.remove(area);
                List<Node> picked = pick(inside);
                if (!picked.isEmpty()) {
                    found.addAll(picked);
                    break;
                }
                if (area.scrollable || area.huge) break;
            }
        }
        return new ArrayList<>(found);
    }

    private List<Node> pick(List<Node> nodes) throws Fail {
        return regex == null ? pickNow(nodes) : Patterns.within(() -> pickNow(nodes));
    }

    private List<Node> pickNow(List<Node> nodes) {
        List<Node> exactly = new ArrayList<>(), partly = new ArrayList<>();
        for (Node node : nodes) {
            int rank = rank(node);
            if (rank == 2) exactly.add(node);
            else if (rank == 1) partly.add(node);
        }
        return exactly.isEmpty() && !exact ? partly : exactly;
    }

    /** 0은 다름, 1은 일부만 같음, 2는 같음. */
    private int rank(Node node) {
        if (editable != null && editable != node.editable) return 0;
        if (clickable != null && clickable != (node.target() != null)) return 0;
        if (res != null && !res.equals(node.res) && !res.equals(node.shortRes())) return 0;
        if (cls != null && !cls.equals(node.cls) && !cls.equals(node.shortClass())
                && !cls.equals(node.cls.substring(node.cls.lastIndexOf('$') + 1))) return 0;
        int rank = 2;
        if (text != null) rank = Math.min(rank, Math.max(rank(text, node.text), rank(text, node.desc)));
        if (desc != null) rank = Math.min(rank, rank(desc, node.desc));
        if (hint != null) rank = Math.min(rank, rank(hint, node.hint));
        if (rank > 0 && regex != null && !matches(node.text) && !matches(node.desc)) return 0;
        return rank;
    }

    private static int rank(String wanted, String actual) {
        String want = norm(wanted), have = norm(actual);
        return have.equals(want) ? 2 : have.contains(want) ? 1 : 0;
    }

    private boolean matches(String value) {
        return !value.isEmpty() && regex.matcher(value).find();
    }

    static String norm(String value) {
        return value.replaceAll("[\\u200B-\\u200F\\u2060\\uFEFF]", "").replaceAll("[\\s\\u00A0\\u2000-\\u200A\\u202F\\u3000]+", " ")
                .trim().toLowerCase(Locale.ROOT);
    }
}
