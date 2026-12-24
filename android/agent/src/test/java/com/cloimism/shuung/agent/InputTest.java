package com.cloimism.shuung.agent;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertThrows;

import org.junit.Test;

import java.nio.charset.StandardCharsets;
import java.util.List;

/** 파일 이름과 내용, 주소 검사. */
public class InputTest {
    private static byte[] bytes(int... values) {
        byte[] bytes = new byte[Math.max(16, values.length)];
        for (int i = 0; i < values.length; i++) bytes[i] = (byte) values[i];
        return bytes;
    }

    @Test
    public void fileNamesCannotLeaveTheFolder() throws Exception {
        assertEquals("영수증 (1).pdf", Files.checkName("영수증 (1).pdf"));
        for (String name : List.of("../a.txt", "a/b.txt", "a\\b.txt", ".hidden", "", "a\n.txt")) {
            assertThrows(name, Fail.class, () -> Files.checkName(name));
        }
    }

    @Test
    public void contentMustMatchTheExtension() throws Exception {
        byte[] jpeg = bytes(0xFF, 0xD8, 0xFF, 0xE0), pdf = "%PDF-1.7 0123456789".getBytes(StandardCharsets.US_ASCII);
        Files.checkType("a.JPG", jpeg, true);
        Files.checkType("a.pdf", pdf, false);
        Files.checkType("a.csv", "이름,값\n".getBytes(StandardCharsets.UTF_8), false);
        assertThrows(Fail.class, () -> Files.checkType("a.png", jpeg, true));
        assertThrows(Fail.class, () -> Files.checkType("a.pdf", pdf, true));
        assertThrows(Fail.class, () -> Files.checkType("a.apk", jpeg, false));
        assertThrows(Fail.class, () -> Files.checkType("a", jpeg, false));
    }

    @Test
    public void onlyWebAddressesOpenByDefault() throws Exception {
        Phone.checkScheme("https", false);
        Phone.checkScheme("market", true);
        assertThrows(Fail.class, () -> Phone.checkScheme("market", false));
        for (String scheme : List.of("file", "content", "javascript", "intent", "data")) {
            assertThrows(scheme, Fail.class, () -> Phone.checkScheme(scheme, true));
        }
    }
}
