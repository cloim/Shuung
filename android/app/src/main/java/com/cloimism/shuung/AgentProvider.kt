package com.cloimism.shuung

import android.content.ContentProvider
import android.content.ContentValues
import android.net.Uri
import android.os.Binder
import android.os.Bundle
import android.os.Process

/** PC가 ADB로 띄운 도우미의 알림 요청에 답한다. ADB 셸이 아니면 받지 않고, 연결 대기를 끄면 함께 멈춘다. */
class AgentProvider : ContentProvider() {
    override fun call(method: String, arg: String?, extras: Bundle?): Bundle {
        if (Binder.getCallingUid() != Process.SHELL_UID) throw SecurityException("ADB 셸만 쓸 수 있습니다")
        val answer = Bundle()
        try {
            if (ShuungService.state == ShuungService.State.STOPPED) throw NoticeProblem("standby_off", "휴대폰의 슈웅에서 연결 대기가 꺼져 있습니다")
            val notices = NoticeService.current
            if (method == "status") return answer.apply { putBoolean("notification_access", notices != null) }
            if (notices == null) {
                throw NoticeProblem("notification_access_off", "사용자가 휴대폰의 슈웅에서 '알림 읽기 허용하기'를 눌러 허용해야 합니다")
            }
            val key = extras?.getString("key").orEmpty()
            when (method) {
                "list" -> answer.putString("notifications", notices.list().toString())
                "reply" -> answer.putBoolean(
                    "acknowledged", notices.reply(key, extras?.getString("message").orEmpty(), extras?.getBoolean("allow_duplicate") == true)
                )
                "action" -> notices.press(key)
                else -> throw NoticeProblem("phone_app_outdated", "휴대폰의 슈웅 앱이 이 기능을 지원하지 않습니다. 새 버전을 설치해 주세요")
            }
        } catch (problem: NoticeProblem) {
            answer.putString("error", problem.code)
            answer.putString("hint", problem.message)
        }
        return answer
    }

    override fun onCreate() = true
    override fun query(uri: Uri, projection: Array<String>?, selection: String?, args: Array<String>?, order: String?) = null
    override fun getType(uri: Uri): String? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, args: Array<String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<String>?) = 0
}
