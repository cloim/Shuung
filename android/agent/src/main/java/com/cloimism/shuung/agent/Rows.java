package com.cloimism.shuung.agent;

import java.util.ArrayList;
import java.util.List;

/** 스크롤하며 읽은 목록을 겹치는 부분 없이 잇는다. */
final class Rows {
    static final class Row {
        final Node node;
        String text;
        String group;

        Row(Node node, String text, String group) {
            this.node = node;
            this.text = text;
            this.group = group;
        }
    }

    final List<Row> all = new ArrayList<>();

    /** 새로 붙은 줄 수. 0이면 더 내려가지 않은 것이다. */
    int merge(List<Row> page) {
        int overlap = 0;
        for (int size = Math.min(all.size(), page.size()); size > 0 && overlap == 0; size--) {
            if (overlaps(page, size)) overlap = size;
        }
        for (int i = 0; i < overlap; i++) {
            // 화면 끝에 걸려 일부만 읽힌 줄은 온전히 읽힌 쪽을 남긴다.
            Row kept = all.get(all.size() - overlap + i), again = page.get(i);
            if (again.text.length() > kept.text.length()) kept.text = again.text;
            if (kept.group == null) kept.group = again.group;
        }
        all.addAll(page.subList(overlap, page.size()));
        return page.size() - overlap;
    }

    private boolean overlaps(List<Row> page, int size) {
        int same = 0;
        for (int i = 0; i < size; i++) {
            String kept = all.get(all.size() - size + i).text, again = page.get(i).text;
            boolean edge = i == 0 || i == size - 1;
            if (kept.equals(again)) same++;
            else if (!edge || !(kept.contains(again) || again.contains(kept))) return false;
        }
        return same > 0 || size == 1;
    }

    /** 위로 읽을 때는 앞뒤를 뒤집어 같은 방법으로 잇는다. */
    static List<Row> reversed(List<Row> rows) {
        List<Row> reversed = new ArrayList<>(rows);
        java.util.Collections.reverse(reversed);
        return reversed;
    }
}
