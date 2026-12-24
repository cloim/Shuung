package com.cloimism.shuung.agent;

import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;

/** 에이전트가 보낸 정규식. 끝나지 않는 식이 휴대폰을 붙들지 못하게 한다. */
final class Patterns {
    /** 멈출 수 없는 정규식이 남아 있는지. 답을 보낸 뒤 도우미가 끝나야 한다. PC가 다시 띄운다. */
    static volatile boolean stuck;

    private Patterns() {}

    static Pattern of(String name, String regex) throws Fail {
        try {
            return Pattern.compile(regex);
        } catch (PatternSyntaxException bad) {
            throw new Fail("invalid_regex", name + "가 올바른 정규식이 아닙니다");
        }
    }

    /** Android의 정규식 엔진은 도는 중에 멈출 수 없어 따로 돌리고 1초만 기다린다. */
    static <T> T within(Callable<T> match) throws Fail {
        FutureTask<T> task = new FutureTask<>(match);
        Thread worker = new Thread(task);
        worker.setDaemon(true);
        worker.start();
        try {
            return task.get(1, TimeUnit.SECONDS);
        } catch (TimeoutException late) {
            stuck = true;
            throw slow();
        } catch (ExecutionException | InterruptedException deep) {
            throw slow();
        }
    }

    private static Fail slow() {
        return new Fail("invalid_regex", "정규식이 너무 오래 걸립니다. 더 단순하게 적어 주세요");
    }
}
