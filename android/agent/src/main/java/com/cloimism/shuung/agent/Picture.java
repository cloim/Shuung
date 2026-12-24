package com.cloimism.shuung.agent;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.RectF;

import java.io.ByteArrayOutputStream;

/** 화면 그림을 잘라 줄이고, 좌표를 읽을 수 있게 눈금을 긋는다. */
final class Picture {
    private static final int MAX_HEIGHT = 2400;
    /** 0~9를 가로 3칸, 세로 5칸으로 적은 모양. 셸에서는 글꼴을 쓸 수 없어 직접 그린다. */
    private static final int[] DIGITS = {075557, 026227, 071747, 071717, 055711, 074717, 074757, 071111, 075757, 075717};

    /** 이 그림이 보여 주는 화면의 부분. */
    final Rect crop;
    final int width, height;
    final byte[] jpeg;

    Picture(Bitmap screen, Rect crop, int maxWidth, int quality, int gridStep) {
        this.crop = crop;
        // 잘라 낸 부분은 크게 볼 수 있게 늘리기도 한다.
        boolean whole = crop.width() == screen.getWidth() && crop.height() == screen.getHeight();
        float scale = whole ? Math.min(1f, (float) maxWidth / crop.width()) : (float) maxWidth / crop.width();
        scale = Math.min(scale, (float) MAX_HEIGHT / crop.height());
        width = Math.max(1, Math.round(crop.width() * scale));
        height = Math.max(1, Math.round(crop.height() * scale));
        Bitmap output = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(output);
        canvas.drawBitmap(screen, crop, new RectF(0, 0, width, height), new Paint(Paint.FILTER_BITMAP_FLAG));
        if (gridStep >= 0) grid(canvas, gridStep == 0 ? 100 : gridStep);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        output.compress(Bitmap.CompressFormat.JPEG, quality, bytes);
        output.recycle();
        jpeg = bytes.toByteArray();
    }

    private void grid(Canvas canvas, int step) {
        Paint line = new Paint();
        line.setColor(Color.argb(150, 255, 0, 80));
        for (int x = step; x < width; x += step) canvas.drawRect(x, 0, x + 1, height, line);
        for (int y = step; y < height; y += step) canvas.drawRect(0, y, width, y + 1, line);
        // 촘촘한 눈금은 50px 이상 벌어진 줄에만 숫자를 적는다.
        int every = step * Math.max(1, (49 + step) / step);
        for (int x = every; x < width; x += every) number(canvas, x, x + 2, 2);
        for (int y = every; y < height; y += every) number(canvas, y, 2, y + 2);
    }

    private static void number(Canvas canvas, int value, int left, int top) {
        String digits = Integer.toString(value);
        int dot = 2;
        Paint paint = new Paint();
        paint.setColor(Color.WHITE);
        canvas.drawRect(left, top, left + digits.length() * 4 * dot + dot, top + 7 * dot, paint);
        paint.setColor(Color.BLACK);
        for (int i = 0; i < digits.length(); i++) {
            int shape = DIGITS[digits.charAt(i) - '0'];
            for (int bit = 0; bit < 15; bit++) {
                if ((shape >> 14 - bit & 1) == 0) continue;
                int x = left + dot + (i * 4 + bit % 3) * dot, y = top + dot + bit / 3 * dot;
                canvas.drawRect(x, y, x + dot, y + dot, paint);
            }
        }
    }

    int screenX(int x) {
        return crop.left + Math.round((x + 0.5f) * crop.width() / width - 0.5f);
    }

    int screenY(int y) {
        return crop.top + Math.round((y + 0.5f) * crop.height() / height - 0.5f);
    }
}
