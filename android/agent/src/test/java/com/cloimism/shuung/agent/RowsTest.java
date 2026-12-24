package com.cloimism.shuung.agent;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

import java.util.ArrayList;
import java.util.List;
import java.util.stream.Collectors;

public class RowsTest {
    private static List<Rows.Row> page(String... texts) {
        List<Rows.Row> rows = new ArrayList<>();
        for (String text : texts) rows.add(new Rows.Row(null, text, null));
        return rows;
    }

    private static String joined(Rows rows) {
        return rows.all.stream().map(row -> row.text).collect(Collectors.joining(","));
    }

    @Test
    public void overlappingRowsAreKeptOnce() {
        Rows rows = new Rows();
        assertEquals(3, rows.merge(page("가", "나", "다")));
        assertEquals(1, rows.merge(page("나", "다", "라")));
        assertEquals(0, rows.merge(page("나", "다", "라")));
        assertEquals("가,나,다,라", joined(rows));
    }

    @Test
    public void rowCutByTheScreenEdgeIsCompleted() {
        Rows rows = new Rows();
        rows.merge(page("가", "나", "다: 제"));
        rows.merge(page("나", "다: 제목 | 내용", "라"));
        assertEquals("가,나,다: 제목 | 내용,라", joined(rows));
    }

    @Test
    public void equalRowsInARowAreNotLost() {
        Rows rows = new Rows();
        rows.merge(page("가", "1000원", "1000원"));
        rows.merge(page("1000원", "1000원", "나"));
        assertEquals("가,1000원,1000원,나", joined(rows));
        rows.merge(page("바", "사"));
        assertEquals("가,1000원,1000원,나,바,사", joined(rows));
    }
}
