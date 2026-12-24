package com.cloimism.shuung.agent;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertThrows;

import org.json.JSONObject;
import org.junit.Test;

import java.util.ArrayList;
import java.util.List;

public class SelectorTest {
    private int top;

    private Node node(String text, String res) {
        Node node = new Node();
        node.text = text;
        node.res = res.isEmpty() ? "" : "com.example:id/" + res;
        node.cls = "android.widget.TextView";
        node.top = top++;
        return node;
    }

    private Node row(String title) {
        Node row = node("", "row");
        row.clickable = true;
        row.add(node(title, "title"));
        Node delete = row.add(node("삭제", "delete"));
        delete.clickable = true;
        return row;
    }

    private List<Node> cart() {
        Node list = node("", "list");
        list.scrollable = true;
        list.add(row("우유 1L"));
        list.add(row("우유"));
        list.add(row("Bread\u00A0  Roll"));
        List<Node> nodes = new ArrayList<>();
        list.each(nodes::add);
        return nodes;
    }

    private static List<Node> find(List<Node> nodes, String json) throws Exception {
        return Selector.of(new JSONObject(json)).find(nodes);
    }

    @Test
    public void exactTextWinsOverPartialText() throws Exception {
        List<Node> nodes = cart();
        assertEquals(1, find(nodes, "{\"text\":\"우유\"}").size());
        assertEquals(2, find(nodes, "{\"text\":\"유\"}").size());
        assertEquals(1, find(nodes, "{\"text\":\"bread roll\"}").size());
        assertEquals(0, find(nodes, "{\"text\":\"빵\"}").size());
    }

    @Test
    public void withinFindsTheButtonOfTheSameRow() throws Exception {
        List<Node> nodes = cart();
        List<Node> found = find(nodes, "{\"text\":\"삭제\",\"within\":\"우유 1L\"}");
        assertEquals(1, found.size());
        assertEquals("우유 1L", found.get(0).parent.children.get(0).text);
        assertEquals(3, find(nodes, "{\"text\":\"삭제\",\"within\":\"#list\"}").size());
        assertEquals("우유", find(nodes, "{\"text\":\"삭제\",\"within\":\"#list\",\"index\":1}").get(0).parent.children.get(0).text);
        assertEquals(0, find(nodes, "{\"text\":\"삭제\",\"index\":9}").size());
    }

    @Test
    public void allConditionsMustMatch() throws Exception {
        List<Node> nodes = cart();
        assertEquals(1, find(nodes, "{\"res_id\":\"title\",\"text_regex\":\"^우유$\"}").size());
        assertEquals(0, find(nodes, "{\"res_id\":\"delete\",\"text\":\"우유\"}").size());
        assertEquals(9, find(nodes, "{\"clickable\":true}").size());
        assertEquals(1, find(nodes, "{\"clickable\":false}").size());
        assertEquals(10, find(nodes, "{\"class\":\"TextView\"}").size());
    }

    @Test
    public void meaninglessSelectorsAreRefused() {
        for (String json : List.of("{}", "{\"index\":1}", "{\"text\":\" \"}", "{\"within\":\"a\"}", "{\"text\":\"a\",\"within\":\"\"}")) {
            assertEquals(json, "invalid_args", assertThrows(Fail.class, () -> Selector.of(new JSONObject(json))).code);
        }
        assertEquals("invalid_regex", assertThrows(Fail.class, () -> Selector.of(new JSONObject("{\"text_regex\":\"(\"}"))).code);
    }

    @Test
    public void slowPatternIsStopped() {
        Node node = node("a".repeat(60) + "!", "");
        Fail late = assertThrows(Fail.class, () -> find(List.of(node), "{\"text_regex\":\"^(a+)+\\\\1b$\"}"));
        assertEquals("invalid_regex", late.code);
    }
}
