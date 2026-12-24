package com.cloimism.shuung.agent;

import android.os.Looper;
import android.os.SystemClock;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * PC가 ADB로 띄우는 도우미. 한 줄에 하나씩 {@code {"id":1,"tool":"click","args":{…}}}를 받아 한 줄로 답한다.
 * 네트워크를 열지 않으며, ADB 연결이 끊기면 입력이 끝나 함께 종료한다.
 */
public final class Main {
    /** 이만큼 요청이 없으면 다른 에이전트가 쓸 수 있게 화면을 놓는다. */
    private static final int LEASE_SECONDS = 30;
    private static final String END = "";

    private Main() {}

    public static void main(String[] args) throws Exception {
        Looper.prepareMainLooper();
        PrintStream output = new PrintStream(System.out, true, "UTF-8");
        // 시스템 코드가 표준 출력에 쓰는 글이 답과 섞이지 않게 한다.
        System.setOut(System.err);
        Phone phone = new Phone(Shell.context());
        LinkedBlockingQueue<String> requests = new LinkedBlockingQueue<>();
        new Thread(() -> {
            try (BufferedReader input = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8))) {
                for (String line; (line = input.readLine()) != null; ) if (!line.isEmpty()) requests.add(line);
            } catch (IOException disconnected) {
                // 아래에서 끝낸다.
            }
            requests.add(END);
            // 하던 동작이 끝나지 않아도 연결이 끊긴 채로 남지 않는다.
            SystemClock.sleep(15_000);
            Runtime.getRuntime().halt(0);
        }).start();
        output.println("{\"ready\":true}");
        while (true) {
            String line = requests.poll(LEASE_SECONDS, TimeUnit.SECONDS);
            if (line == null) {
                phone.screen().release();
                if (phone.standingBy()) continue;
                break;
            }
            if (line.equals(END)) break;
            output.println(answer(phone, line));
            if (Patterns.stuck) break;
        }
        phone.screen().release();
        System.exit(0);
    }

    private static JSONObject answer(Phone phone, String line) throws JSONException {
        JSONObject request = new JSONObject(line);
        JSONObject answer;
        try {
            if (!phone.standingBy()) {
                phone.screen().release();
                throw new Fail("standby_off", "휴대폰의 슈웅에서 연결 대기가 꺼져 있습니다. 사용자가 켜야 다시 쓸 수 있습니다");
            }
            answer = phone.run(request.getString("tool"), request.getJSONObject("args"));
        } catch (Fail fail) {
            answer = fail.extra.put("outcome", fail.outcome).put("error_code", fail.code).put("hint", fail.getMessage());
        } catch (Exception broken) {
            answer = new JSONObject().put("outcome", "unknown").put("error_code", "helper_failed").put("hint", String.valueOf(broken));
        }
        if (Patterns.stuck) answer.put("closing", true);
        return answer.put("id", request.getInt("id"));
    }
}
