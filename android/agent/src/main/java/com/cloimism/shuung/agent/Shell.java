package com.cloimism.shuung.agent;

import android.annotation.SuppressLint;
import android.app.KeyguardManager;
import android.content.ClipData;
import android.content.Context;
import android.content.ContextWrapper;
import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.os.ParcelFileDescriptor;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;

/** ADB 셸 권한으로 시스템 서비스를 부르는 통로. 공개되지 않은 API는 모두 여기서만 쓴다. */
@SuppressLint({"PrivateApi", "DiscouragedPrivateApi", "SoonBlockedPrivateApi"})
final class Shell {
    private static final String PACKAGE = "com.android.shell";

    private Shell() {}

    /** 시스템 서비스가 ADB 셸로 알아보는 컨텍스트. */
    static Context context() throws ReflectiveOperationException {
        Class<?> thread = Class.forName("android.app.ActivityThread");
        Context system = (Context) thread.getMethod("getSystemContext").invoke(thread.getMethod("systemMain").invoke(null));
        Context shell;
        try {
            shell = system.createPackageContext(PACKAGE, 0);
        } catch (android.content.pm.PackageManager.NameNotFoundException missing) {
            throw new ReflectiveOperationException(missing);
        }
        try {
            // Android 17은 창 관리자를 처음 찾을 때 앱에만 있는 공유 메모리를 읽다가 한 번 실패한다. 두 번째부터는 읽지 않는다.
            shell.getSystemService(KeyguardManager.class);
        } catch (IllegalStateException first) {
            // 첫 요청이 대신 실패하지 않게 여기서 넘긴다.
        }
        return new ContextWrapper(shell) {
            @Override
            public String getPackageName() {
                return PACKAGE;
            }

            @Override
            public String getOpPackageName() {
                return PACKAGE;
            }
        };
    }

    private static IBinder service(String name) throws ReflectiveOperationException {
        return (IBinder) Class.forName("android.os.ServiceManager").getMethod("getService", String.class).invoke(null, name);
    }

    /** dumpsys와 같은 내용. 프로그램을 새로 띄우지 않아 몇 ms면 끝난다. */
    static String dump(String service, String... args) {
        try {
            ParcelFileDescriptor[] pipe = ParcelFileDescriptor.createPipe();
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            Thread reader = new Thread(() -> copy(new ParcelFileDescriptor.AutoCloseInputStream(pipe[0]), bytes));
            reader.start();
            try {
                service(service).dump(pipe[1].getFileDescriptor(), args);
            } finally {
                pipe[1].close();
            }
            reader.join(5000);
            return new String(bytes.toByteArray(), StandardCharsets.UTF_8);
        } catch (Exception failed) {
            // 빈 결과는 보호 확인에서 "알 수 없음"으로 막힌다.
            return "";
        }
    }

    /** 인자를 그대로 넘겨 실행한다. 셸을 거치지 않으므로 글자가 명령으로 해석되지 않는다. */
    static String run(String... command) throws Fail {
        try {
            Process process = new ProcessBuilder(command).redirectErrorStream(true).start();
            process.getOutputStream().close();
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            copy(process.getInputStream(), bytes);
            process.waitFor();
            return new String(bytes.toByteArray(), StandardCharsets.UTF_8);
        } catch (IOException | InterruptedException failed) {
            throw new Fail("command_failed", "휴대폰에서 명령을 실행하지 못했습니다").unknown();
        }
    }

    private static void copy(InputStream input, ByteArrayOutputStream output) {
        byte[] buffer = new byte[65536];
        try (input) {
            for (int read; (read = input.read(buffer)) > 0; ) output.write(buffer, 0, read);
        } catch (IOException ended) {
            // 여기까지 읽은 것만 쓴다.
        }
    }

    static ClipData clipboard() throws Fail {
        return (ClipData) clipboard("getPrimaryClip", null);
    }

    static void clipboard(ClipData clip) throws Fail {
        clipboard("setPrimaryClip", clip);
    }

    /** Android 버전마다 뒤에 붙는 인자가 달라 형식에 맞춰 채운다. */
    private static Object clipboard(String name, ClipData clip) throws Fail {
        try {
            Object clipboard = Class.forName("android.content.IClipboard$Stub").getMethod("asInterface", IBinder.class)
                    .invoke(null, service("clipboard"));
            for (Method method : clipboard.getClass().getMethods()) {
                if (!method.getName().equals(name)) continue;
                Class<?>[] types = method.getParameterTypes();
                Object[] args = new Object[types.length];
                boolean named = false;
                for (int i = 0; i < types.length; i++) {
                    if (types[i] == ClipData.class) args[i] = clip;
                    else if (types[i] == int.class) args[i] = 0;
                    else if (types[i] == boolean.class) args[i] = false;
                    else if (types[i] == String.class && !named) {
                        args[i] = PACKAGE;
                        named = true;
                    }
                }
                return method.invoke(clipboard, args);
            }
        } catch (ReflectiveOperationException failed) {
            // 아래에서 알린다.
        }
        throw new Fail("clipboard_unavailable", "이 휴대폰에서는 클립보드를 쓸 수 없습니다");
    }

    /** 휴대폰의 슈웅 앱에 묻는다. 앱은 ADB 셸의 요청만 받는다. */
    static Bundle ask(String method, Bundle args) throws Fail {
        String authority = Guard.SHUUNG + ".agent";
        IBinder token = new Binder();
        try {
            Object manager = Class.forName("android.app.ActivityManager").getMethod("getService").invoke(null);
            Object holder = manager.getClass().getMethod("getContentProviderExternal", String.class, int.class, IBinder.class, String.class)
                    .invoke(manager, authority, 0, token, "shuung");
            Object provider = holder == null ? null : holder.getClass().getField("provider").get(holder);
            if (provider == null) {
                throw new Fail("phone_app_outdated", "휴대폰의 슈웅 앱이 이 기능을 지원하지 않습니다. 새 버전을 설치해 주세요");
            }
            try {
                android.content.AttributionSource source =
                        new android.content.AttributionSource.Builder(android.os.Process.SHELL_UID).setPackageName(PACKAGE).build();
                Method call = Class.forName("android.content.IContentProvider").getMethod("call",
                        android.content.AttributionSource.class, String.class, String.class, String.class, Bundle.class);
                Bundle answer = (Bundle) call.invoke(provider, source, authority, method, null, args);
                if (answer == null) throw new Fail("phone_app_outdated", "휴대폰의 슈웅 앱이 답하지 않았습니다");
                return answer;
            } finally {
                manager.getClass().getMethod("removeContentProviderExternalAsUser", String.class, IBinder.class, int.class)
                        .invoke(manager, authority, token, 0);
            }
        } catch (InvocationTargetException failed) {
            throw new Fail("phone_app_failed", "휴대폰의 슈웅 앱이 요청을 처리하지 못했습니다: " + failed.getCause()).unknown();
        } catch (ReflectiveOperationException failed) {
            throw new Fail("unsupported", "이 Android 버전에서는 슈웅 앱에 물어볼 수 없습니다: " + failed);
        }
    }
}
