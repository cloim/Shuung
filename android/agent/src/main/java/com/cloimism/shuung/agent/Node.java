package com.cloimism.shuung.agent;

import android.view.accessibility.AccessibilityNodeInfo;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

/** 화면 요소 하나를 읽은 순간의 값. */
final class Node {
    static final Comparator<Node> READING_ORDER =
            Comparator.<Node>comparingInt(node -> node.top).thenComparingInt(node -> node.left);

    int id;
    String cls = "", text = "", desc = "", hint = "", res = "", pkg = "";
    int left, top, right, bottom;
    boolean clickable, longClickable, scrollable, editable, checkable, checked, selected, focused, password;
    boolean enabled = true;
    /** 화면의 4분의 3이 넘는 요소. 안의 글을 눌렀을 때 대신 눌러서는 안 된다. */
    boolean huge;
    Node parent;
    final List<Node> children = new ArrayList<>();
    AccessibilityNodeInfo info;
    int window;

    Node add(Node child) {
        child.parent = this;
        children.add(child);
        return child;
    }

    boolean interactive() {
        return clickable || longClickable || scrollable || editable || checkable;
    }

    String shortClass() {
        return cls.substring(cls.lastIndexOf('.') + 1);
    }

    String shortRes() {
        int at = res.indexOf(":id/");
        return at < 0 ? res : res.substring(at + 4);
    }

    /** 자기 글, 없으면 설명. */
    String label() {
        return text.isEmpty() ? desc : text;
    }

    int x() {
        return (left + right) / 2;
    }

    int y() {
        return (top + bottom) / 2;
    }

    /** 누르면 반응할 요소. 자신이거나, 자신을 감싼 줄이나 카드다. */
    Node target() {
        for (Node node = this; node != null; node = node.parent) {
            if (node.clickable || node.longClickable || node.editable || node.checkable) {
                return node.huge && node != this ? null : node;
            }
            if (node.scrollable || node.huge) return null;
        }
        return null;
    }

    /** 웹 화면 안의 요소인지. */
    boolean inWeb() {
        for (Node node = parent; node != null; node = node.parent) if (node.cls.equals("android.webkit.WebView")) return true;
        return false;
    }

    /** 같은 창에서 나중에 그려져 이 자리를 덮는, 누를 수 있는 다른 요소. 아래쪽 메뉴에 반쯤 가린 줄 같은 때다. */
    Node cover(List<Node> nodes, int x, int y) {
        for (Node node : nodes) {
            if (node.window == window && node.id > id && node.clickable && !node.within(this)
                    && x >= node.left && x < node.right && y >= node.top && y < node.bottom) return node;
        }
        return null;
    }

    private boolean within(Node other) {
        for (Node node = this; node != null; node = node.parent) if (node == other) return true;
        return false;
    }

    /** 자기와, 따로 누를 수 없는 자손의 글을 모은 한 줄. */
    String folded() {
        List<String> labels = new ArrayList<>();
        collect(labels, true);
        return String.join(" | ", labels);
    }

    /** 누를 수 있는 자손까지 모두 모은 한 줄. */
    String allText() {
        List<String> labels = new ArrayList<>();
        collect(labels, false);
        return String.join(" | ", labels);
    }

    private void collect(List<String> labels, boolean stopAtInteractive) {
        String label = label();
        if (!label.isEmpty() && !labels.contains(label)) labels.add(label);
        for (Node child : children) {
            if (!(stopAtInteractive && child.interactive())) child.collect(labels, stopAtInteractive);
        }
    }

    void each(java.util.function.Consumer<Node> visit) {
        visit.accept(this);
        for (Node child : children) child.each(visit);
    }

    boolean samePlace(Node other) {
        return left == other.left && top == other.top && right == other.right && bottom == other.bottom;
    }

    /** 종류와 내용이 같은지. 줄 안의 글까지 비교하므로 재사용된 줄을 다른 줄로 착각하지 않는다. */
    boolean alike(Node other) {
        boolean container = scrollable || huge;
        return cls.equals(other.cls) && res.equals(other.res) && pkg.equals(other.pkg)
                && (editable || container || allText().equals(other.allText()));
    }
}
