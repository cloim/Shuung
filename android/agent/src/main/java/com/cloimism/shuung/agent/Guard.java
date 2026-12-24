package com.cloimism.shuung.agent;

import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** 에이전트가 보거나 만지면 안 되는 화면을 가린다. 상태를 알 수 없으면 막는다. */
final class Guard {
    static final String SHUUNG = "com.cloimism.shuung";
    /** 캡처를 막는 창. 은행, 인증서, 비밀번호 앱은 대부분 이 표시를 쓴다. */
    private static final int FLAG_SECURE = 0x2000;
    /** 보안 표시가 없어도 가리는 앱. 패키지 이름에 이 말이 들어 있으면 가린다. */
    private static final List<String> PROTECTED = List.of(
            "bank", "card", "pay", "wallet", "securities", "toss", "authenticator", "password", "samsungpass",
            "bitwarden", "keepass");
    private static final Pattern POSTED = Pattern.compile("NotificationRecord\\(\\S+ pkg=(\\S+)");

    private Guard() {}

    static boolean isProtected(String pkg) {
        String name = pkg.toLowerCase(Locale.ROOT);
        return PROTECTED.stream().anyMatch(name::contains);
    }

    /** 앱을 열거나 알림을 다루기 전에 그 앱을 다뤄도 되는지 본다. */
    static void checkApp(String pkg) throws Fail {
        if (pkg.equals(SHUUNG)) throw new Fail("protected_ui", "슈웅 앱은 사용자가 직접 다룹니다");
        if (isProtected(pkg)) throw blocked();
    }

    private static Fail blocked() {
        return new Fail("blocked_app", "금융, 비밀번호 앱처럼 보호된 화면입니다. 이 앱의 일은 사용자가 직접 해야 합니다. 다른 일을 하려면 phone_global_action의 home으로 나가 주세요");
    }

    /**
     * 보이는 창을 모두 확인한다. 화면을 나눠 쓰거나 작은 창으로 떠 있어도 걸러진다.
     *
     * @param windows {@code dumpsys window visible}의 출력
     * @param notifications 알림창이 보일 때만 부르는 {@code dumpsys notification}의 출력
     */
    static void check(String windows, java.util.function.Supplier<String> notifications) throws Fail {
        String[] parts = windows.split("(?m)^\\s*Window #\\d+ ");
        boolean any = false, shade = false;
        for (int i = 1; i < parts.length; i++) {
            String part = parts[i];
            String flags = value(part, "fl="), pkg = value(part, "package=");
            if (flags == null || pkg == null) throw unknown();
            if (part.contains("isVisible=false")) continue;
            any = true;
            if (isSecure(flags) || isProtected(pkg)) throw blocked();
            if (pkg.equals(SHUUNG)) throw new Fail("protected_ui", "슈웅 앱이 보이는 동안은 멈춥니다. phone_global_action의 home으로 나갈 수 있습니다");
            shade |= part.substring(0, Math.max(0, part.indexOf('\n'))).contains(" NotificationShade}");
        }
        if (!any) throw unknown();
        if (shade) {
            Set<String> posted = posted(notifications.get());
            if (posted == null) throw unknown();
            if (posted.stream().anyMatch(Guard::isProtected)) {
                throw new Fail("blocked_notification", "보호된 앱의 알림이 알림창에 있어 볼 수 없습니다. dismiss_notifications로 닫아 주세요");
            }
        }
    }

    private static Fail unknown() {
        return new Fail("screen_unknown", "화면에 보호할 내용이 있는지 확인하지 못해 멈췄습니다");
    }

    /** 지금 떠 있는 알림의 앱. 형식이 다르면 null. */
    static Set<String> posted(String dump) {
        if (!dump.contains("Notification List:")) return null;
        Set<String> packages = new HashSet<>();
        for (Matcher found = POSTED.matcher(dump); found.find(); ) packages.add(found.group(1));
        return packages;
    }

    private static String value(String part, String name) {
        Matcher found = Pattern.compile("(?:^|\\s)" + name + "([^\\n]*)").matcher(part);
        if (!found.find()) return null;
        String line = found.group(1).trim();
        return name.equals("fl=") ? line : line.split("\\s")[0];
    }

    /** 기기에 따라 16진수나 이름으로 나온다. */
    static boolean isSecure(String flags) {
        String first = flags.split("\\s")[0].replace("0x", "");
        try {
            return (Long.parseLong(first, 16) & FLAG_SECURE) != 0;
        } catch (NumberFormatException names) {
            for (String name : flags.split("[\\s|]+")) if (name.equals("SECURE") || name.equals("FLAG_SECURE")) return true;
            return false;
        }
    }
}
