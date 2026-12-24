package com.cloimism.shuung.agent;

import android.os.Environment;
import android.util.Base64;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.Arrays;
import java.util.Comparator;
import java.util.Locale;
import java.util.Map;

/** 갤러리와 다운로드의 슈웅 폴더에만 파일을 넣고, 다운로드의 슈웅 폴더에서만 꺼낸다. */
final class Files {
    static final long MAX_BYTES = 8 * 1024 * 1024;
    private static final Map<String, String> TYPES = Map.of(
            "jpg", "image/jpeg", "jpeg", "image/jpeg", "png", "image/png", "webp", "image/webp",
            "pdf", "application/pdf", "txt", "text/plain", "csv", "text/csv");

    private Files() {}

    private static File inbox() {
        return new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "Shuung");
    }

    static JSONObject write(JSONObject args) throws Fail, JSONException {
        String name = checkName(args.getString("filename"));
        boolean gallery = args.getString("destination").equals("gallery");
        byte[] bytes;
        try {
            bytes = Base64.decode(args.getString("data_base64"), Base64.DEFAULT);
        } catch (IllegalArgumentException bad) {
            throw Fail.args("data_base64가 올바르지 않습니다");
        }
        if (bytes.length > MAX_BYTES) throw new Fail("file_too_large", "8MB보다 큰 파일은 보낼 수 없습니다");
        checkType(name, bytes, gallery);
        File folder = gallery ? new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_PICTURES), "Shuung") : inbox();
        folder.mkdirs();
        File file = free(folder, name);
        try (FileOutputStream output = new FileOutputStream(file)) {
            output.write(bytes);
        } catch (IOException failed) {
            file.delete();
            throw new Fail("save_failed", "휴대폰에 저장하지 못했습니다. 남은 공간을 확인해 주세요");
        }
        return new JSONObject().put("outcome", "sent").put("file_name", file.getName()).put("path", file.getPath()).put("size_bytes", bytes.length);
    }

    static JSONObject list(String query, int limit) throws JSONException {
        File[] files = inbox().listFiles(file -> file.isFile() && !file.isHidden()
                && file.getName().toLowerCase(Locale.ROOT).contains(query.toLowerCase(Locale.ROOT)));
        JSONArray list = new JSONArray();
        if (files != null) {
            Arrays.sort(files, Comparator.comparingLong(File::lastModified).reversed());
            for (File file : files) {
                if (list.length() == limit) break;
                list.put(new JSONObject().put("filename", file.getName()).put("size_bytes", file.length()).put("modified", file.lastModified()));
            }
        }
        return new JSONObject().put("folder", "Download/Shuung").put("files", list);
    }

    static JSONObject get(String filename) throws Fail, JSONException {
        File file = new File(inbox(), checkName(filename));
        if (!file.isFile()) throw new Fail("file_not_found", "휴대폰의 Download/Shuung에 그 파일이 없습니다. list로 확인해 주세요");
        if (file.length() > MAX_BYTES) throw new Fail("file_too_large", "8MB보다 큰 파일은 받을 수 없습니다");
        try {
            byte[] bytes = java.nio.file.Files.readAllBytes(file.toPath());
            return new JSONObject().put("filename", file.getName()).put("size_bytes", bytes.length)
                    .put("data_base64", Base64.encodeToString(bytes, Base64.NO_WRAP));
        } catch (IOException failed) {
            throw new Fail("read_failed", "파일을 읽지 못했습니다");
        }
    }

    /** 폴더를 벗어나거나 숨는 이름을 막는다. */
    static String checkName(String name) throws Fail {
        boolean bad = name.isBlank() || name.length() > 120 || name.startsWith(".") || !name.equals(name.trim())
                || name.chars().anyMatch(letter -> letter < 32 || "/\\:*?\"<>|".indexOf(letter) >= 0);
        if (bad) throw Fail.args("쓸 수 없는 파일 이름입니다");
        return name;
    }

    static void checkType(String name, byte[] bytes, boolean gallery) throws Fail {
        String type = TYPES.get(name.substring(name.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT));
        if (type == null || gallery && !type.startsWith("image/")) {
            throw new Fail("invalid_file_type", "갤러리에는 JPG, PNG, WebP를, 다운로드에는 PDF, TXT, CSV까지 넣을 수 있습니다");
        }
        String head = new String(bytes, 0, Math.min(12, bytes.length), java.nio.charset.StandardCharsets.ISO_8859_1);
        boolean same = switch (type) {
            case "image/jpeg" -> head.startsWith("\u00FF\u00D8\u00FF");
            case "image/png" -> head.startsWith("\u0089PNG");
            case "image/webp" -> head.startsWith("RIFF") && head.endsWith("WEBP");
            case "application/pdf" -> head.startsWith("%PDF");
            default -> true;
        };
        if (!same) throw new Fail("invalid_file_type", "파일 내용이 확장자와 다릅니다");
    }

    /** 같은 이름이 있으면 덮어쓰지 않고 번호를 붙인다. */
    private static File free(File folder, String name) {
        int dot = name.lastIndexOf('.');
        File file = new File(folder, name);
        for (int i = 1; file.exists(); i++) file = new File(folder, name.substring(0, dot) + " (" + i + ")" + name.substring(dot));
        return file;
    }
}
