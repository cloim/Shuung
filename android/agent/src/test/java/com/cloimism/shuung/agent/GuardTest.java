package com.cloimism.shuung.agent;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class GuardTest {
    private static final String HEAD = "WINDOW MANAGER WINDOWS (dumpsys window windows)\n";

    private static String window(int number, String name, String pkg, String flags) {
        return "  Window #" + number + " Window{1a2b u0 " + name + "}:\n    mOwnerUid=10100 package=" + pkg + " appop=NONE\n"
                + "    mAttrs={(0,0)(fillxfill) ty=BASE_APPLICATION\n      fl=" + flags + "\n      pfl=0}\n";
    }

    private static String verdict(String windows, String notifications) {
        try {
            Guard.check(windows, () -> notifications);
            return "open";
        } catch (Fail fail) {
            return fail.code;
        }
    }

    @Test
    public void ordinaryScreenIsOpen() {
        String app = window(0, "com.example/.Main", "com.example", "81810100");
        assertEquals("open", verdict(HEAD + app, null));
        assertEquals("open", verdict(HEAD + window(0, "com.example/.Main", "com.example", "LAYOUT_IN_SCREEN HARDWARE_ACCELERATED"), null));
    }

    @Test
    public void anyProtectedWindowStopsEverything() {
        String app = window(0, "com.example/.Main", "com.example", "81810100");
        assertEquals("blocked_app", verdict(HEAD + app + window(1, "b", "com.example.secret", "81812100"), null));
        assertEquals("blocked_app", verdict(HEAD + app + window(1, "b", "com.example.secret", "LAYOUT_IN_SCREEN SECURE"), null));
        assertEquals("blocked_app", verdict(HEAD + app + window(1, "b", "com.some.MyBank", "81810100"), null));
        assertEquals("protected_ui", verdict(HEAD + app + window(1, "b", Guard.SHUUNG, "81810100"), null));
    }

    @Test
    public void shadeIsClosedWhileAProtectedAppHasANotification() {
        String shade = HEAD + window(0, "NotificationShade", "com.android.systemui", "81810100");
        String list = "  Notification List:\n    NotificationRecord(0x0abc pkg=com.example user=UserHandle{0} id=1\n";
        assertEquals("open", verdict(shade, list));
        assertEquals("blocked_notification", verdict(shade, list + "    NotificationRecord(0x0abd pkg=com.some.bank user=UserHandle{0} id=2\n"));
        assertEquals("screen_unknown", verdict(shade, "다른 형식"));
    }

    @Test
    public void unreadableStateIsNotTreatedAsSafe() {
        assertEquals("screen_unknown", verdict("", null));
        assertEquals("screen_unknown", verdict(HEAD, null));
        assertEquals("screen_unknown", verdict(HEAD + "  Window #0 Window{1a u0 a}:\n    package=com.example\n", null));
    }

    @Test
    public void protectedNames() {
        assertTrue(Guard.isProtected("com.kbstar.kbBank") && Guard.isProtected("viva.republica.toss"));
        assertFalse(Guard.isProtected("com.android.settings"));
    }
}
