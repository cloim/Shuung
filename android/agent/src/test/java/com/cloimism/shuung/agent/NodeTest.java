package com.cloimism.shuung.agent;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertSame;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

import java.util.ArrayList;
import java.util.List;

public class NodeTest {
    private int nextId = 1;

    private Node node(String cls, int top, int bottom) {
        Node node = new Node();
        node.id = nextId++;
        node.cls = cls;
        node.right = 100;
        node.top = top;
        node.bottom = bottom;
        return node;
    }

    @Test
    public void onlyNodesInsideTheWebViewAreInWeb() {
        Node web = node("android.webkit.WebView", 0, 200);
        Node link = web.add(node("android.view.View", 0, 10)).add(node("android.view.View", 0, 10));
        assertTrue(link.inWeb());
        assertFalse(web.inWeb());
        assertFalse(node("android.widget.Button", 0, 10).inWeb());
    }

    @Test
    public void laterButtonCoversButOwnContentDoesNot() {
        Node web = node("android.webkit.WebView", 0, 200);
        Node row = web.add(node("android.widget.Button", 150, 200));
        row.clickable = true;
        Node inner = row.add(node("android.view.View", 160, 190));
        inner.clickable = true;
        Node menu = web.add(node("android.view.View", 170, 200));
        menu.clickable = true;
        List<Node> nodes = new ArrayList<>();
        web.each(nodes::add);
        assertSame(menu, row.cover(nodes, 50, 175));
        assertNull(row.cover(nodes, 50, 165));
        // 위에 떠 있는 단추를 누를 때 아래의 줄은 상관없다.
        assertNull(menu.cover(nodes, 50, 175));
        menu.window = 1;
        assertNull(row.cover(nodes, 50, 175));
    }
}
