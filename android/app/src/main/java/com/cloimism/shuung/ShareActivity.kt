package com.cloimism.shuung

import android.app.Activity
import android.app.AlertDialog
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.widget.Toast

/** 다른 앱의 공유 메뉴에서 받은 파일을 PC의 에이전트가 꺼내 갈 수 있는 다운로드/Shuung 폴더에 복사한다. */
class ShareActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.setHideOverlayWindows(true)
        val files = shared()
        if (files.isEmpty()) return finish()
        // 다른 앱이 몰래 넣지 못하게 사용자에게 확인한다.
        AlertDialog.Builder(this)
            .setTitle(if (files.size == 1) "이 파일을 에이전트에게 줄까요?" else "파일 ${files.size}개를 에이전트에게 줄까요?")
            .setMessage(files.joinToString("\n") { name(it) } + "\n\n다운로드의 Shuung 폴더에 복사합니다. 지우면 더는 볼 수 없습니다")
            .setPositiveButton("주기") { _, _ -> save(files) }
            .setNegativeButton("취소", null)
            .setOnDismissListener { finish() }
            .show()
    }

    @Suppress("DEPRECATION")
    private fun shared(): List<Uri> {
        val files = if (intent.action == Intent.ACTION_SEND_MULTIPLE) {
            intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM).orEmpty()
        } else {
            listOfNotNull(intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM))
        }
        // 슈웅 자신의 파일을 가리키는 주소는 받지 않는다.
        return files.filter { it.scheme == "content" && it.authority?.startsWith(packageName) == false }.take(20)
    }

    private fun name(file: Uri): String {
        val name = contentResolver.query(file, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { if (it.moveToFirst()) it.getString(0) else null }
        return name.orEmpty().replace(Regex("""[/\\:*?"<>|\p{Cntrl}]"""), "_").trim().trimStart('.').takeLast(100).ifEmpty { "파일" }
    }

    private fun save(files: List<Uri>) {
        val app = applicationContext
        val names = files.map { it to name(it) }
        Thread {
            val saved = names.count { (file, name) -> runCatching { copy(file, name) }.isSuccess }
            app.mainExecutor.execute {
                Toast.makeText(app, if (saved == files.size) "에이전트에게 주었습니다" else "파일을 복사하지 못했습니다", Toast.LENGTH_SHORT).show()
            }
        }.start()
    }

    private fun copy(file: Uri, name: String) {
        val resolver = applicationContext.contentResolver
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, name)
            put(MediaStore.MediaColumns.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/Shuung")
            resolver.getType(file)?.let { put(MediaStore.MediaColumns.MIME_TYPE, it) }
        }
        val target = checkNotNull(resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values))
        try {
            checkNotNull(resolver.openInputStream(file)).use { input ->
                checkNotNull(resolver.openOutputStream(target)).use(input::copyTo)
            }
        } catch (failed: Exception) {
            resolver.delete(target, null, null)
            throw failed
        }
    }
}
