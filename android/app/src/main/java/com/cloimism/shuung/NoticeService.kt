package com.cloimism.shuung

import android.app.Notification
import android.app.PendingIntent
import android.app.RemoteInput
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.SystemClock
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.json.JSONArray
import org.json.JSONObject

/** 하지 못한 이유. 코드와 설명은 PC의 에이전트에 그대로 전해진다. */
class NoticeProblem(val code: String, hint: String) : Exception(hint)

/**
 * 사용자가 알림 접근을 허용하면 최근 알림을 메모리에만 기억한다. 파일로 남기거나 스스로 보내지 않으며,
 * PC가 물을 때만 [AgentProvider]가 꺼내 간다.
 */
class NoticeService : NotificationListenerService() {
    private class Notice(val posted: StatusBarNotification, val active: Boolean)

    /** 답장이나 단추를 가리키는 일회용 열쇠. 알려 준 뒤 알림이 바뀌었으면 쓰지 않는다. */
    private class Handle(val notice: String, val postTime: Long, val index: Int)

    private val notices = LinkedHashMap<String, Notice>()
    private val handles = object : LinkedHashMap<String, Handle>() {
        override fun removeEldestEntry(eldest: Map.Entry<String, Handle>) = size > 1000
    }
    private val replied = HashMap<String, Long>()
    private var issued = 0

    override fun onListenerConnected() {
        synchronized(this) { activeNotifications.orEmpty().sortedBy { it.postTime }.forEach(::remember) }
        current = this
    }

    override fun onListenerDisconnected() {
        current = null
        synchronized(this) {
            notices.clear()
            handles.clear()
        }
    }

    override fun onNotificationPosted(posted: StatusBarNotification) = synchronized(this) { remember(posted) }

    override fun onNotificationRemoved(removed: StatusBarNotification) = synchronized(this) {
        notices[removed.key]?.let { notices[removed.key] = Notice(it.posted, active = false) }
        Unit
    }

    private fun remember(posted: StatusBarNotification) {
        // 여러 알림을 묶어 보여 주는 제목 알림은 내용이 겹친다.
        if (posted.notification.flags and Notification.FLAG_GROUP_SUMMARY != 0) return
        notices.remove(posted.key)
        notices[posted.key] = Notice(posted, active = true)
        while (notices.size > REMEMBERED) notices.remove(notices.keys.first())
    }

    @Synchronized
    fun list(): JSONArray {
        val list = JSONArray()
        for (notice in notices.values.reversed()) {
            val posted = notice.posted
            val extras = posted.notification.extras
            val json = JSONObject().put("package", posted.packageName).put("app", label(posted.packageName))
                .put("title", extras.text(Notification.EXTRA_CONVERSATION_TITLE) ?: extras.text(Notification.EXTRA_TITLE) ?: "")
                .put("text", content(extras)).put("posted_at", posted.postTime).put("active", notice.active)
            if (notice.active) {
                val actions = posted.notification.actions.orEmpty()
                val reply = actions.indexOfFirst { replyInput(it) != null }
                if (reply >= 0) json.put("reply_key", issue(posted, reply))
                val buttons = JSONArray()
                actions.forEachIndexed { index, action ->
                    if (isButton(posted, action)) {
                        buttons.put(JSONObject().put("label", action.title.toString()).put("action_key", issue(posted, index)))
                    }
                }
                if (buttons.length() > 0) json.put("actions", buttons)
            }
            list.put(json)
        }
        return list
    }

    private fun content(extras: Bundle): String {
        val messages = Notification.MessagingStyle.Message
            .getMessagesFromBundleArray(extras.getParcelableArray(Notification.EXTRA_MESSAGES))
        if (messages.isNotEmpty()) {
            return messages.joinToString("\n") { message ->
                listOfNotNull(message.senderPerson?.name, message.text).joinToString(": ")
            }
        }
        return extras.text(Notification.EXTRA_BIG_TEXT) ?: extras.text(Notification.EXTRA_TEXT) ?: ""
    }

    private fun Bundle.text(key: String) = getCharSequence(key)?.toString()?.takeIf(String::isNotBlank)

    private fun label(pkg: String): String = runCatching {
        packageManager.getApplicationLabel(packageManager.getApplicationInfo(pkg, 0)).toString()
    }.getOrDefault(pkg)

    private fun issue(posted: StatusBarNotification, index: Int): String {
        val key = "n${posted.postTime.toString(36)}-${++issued}"
        handles[key] = Handle(posted.key, posted.postTime, index)
        return key
    }

    private fun replyInput(action: Notification.Action): RemoteInput? =
        action.remoteInputs?.firstOrNull { it.allowFreeFormInput }

    /** 잠금을 풀어야 하거나 글을 더 받아야 하는 단추, 다른 앱이 만든 단추는 누르지 않는다. */
    private fun isButton(posted: StatusBarNotification, action: Notification.Action): Boolean =
        !action.title.isNullOrBlank() && !action.isAuthenticationRequired && action.remoteInputs.isNullOrEmpty() &&
            action.dataOnlyRemoteInputs.isNullOrEmpty() && action.actionIntent?.creatorPackage == posted.packageName

    private fun find(key: String): Pair<StatusBarNotification, Notification.Action> {
        val handle = handles[key] ?: throw NoticeProblem("notification_gone", GONE)
        val notice = notices[handle.notice]?.takeIf { it.active } ?: throw NoticeProblem("notification_gone", GONE)
        val action = notice.posted.notification.actions?.getOrNull(handle.index)
        if (notice.posted.postTime != handle.postTime || action == null) {
            throw NoticeProblem("notification_changed", "알림에 새 내용이 왔습니다. 다시 읽고 확인한 뒤 해 주세요")
        }
        return notice.posted to action
    }

    /** 답장한 뒤 앱이 알림을 고치거나 지웠으면 true. */
    fun reply(key: String, message: String, allowDuplicate: Boolean): Boolean {
        val posted = synchronized(this) {
            val (posted, action) = find(key)
            val input = replyInput(action) ?: throw NoticeProblem("notification_changed", GONE)
            val now = SystemClock.elapsedRealtime()
            replied.values.removeIf { now - it > 60_000 }
            if (!allowDuplicate && "${posted.key}\n$message" in replied) {
                throw NoticeProblem("duplicate_suspected", "1분 안에 같은 답장을 보냈습니다. 정말 또 보내려면 allow_duplicate를 켜 주세요")
            }
            val intent = Intent()
            RemoteInput.addResultsToIntent(action.remoteInputs, intent, Bundle().apply { putCharSequence(input.resultKey, message) })
            RemoteInput.setResultsSource(intent, RemoteInput.SOURCE_FREE_FORM_INPUT)
            send { action.actionIntent.send(this, 0, intent) }
            replied["${posted.key}\n$message"] = now
            posted
        }
        repeat(20) {
            Thread.sleep(100)
            val now = synchronized(this) { notices[posted.key] }
            if (now == null || !now.active || now.posted !== posted) return true
        }
        return false
    }

    /** 한 번 쓴 알림의 열쇠는 모두 버려 같은 단추를 두 번 누르지 않게 한다. */
    @Synchronized
    fun press(key: String) {
        val (posted, action) = find(key)
        if (!isButton(posted, action)) throw NoticeProblem("notification_changed", GONE)
        handles.values.removeIf { it.notice == posted.key }
        send { action.actionIntent.send() }
    }

    private fun send(deliver: () -> Unit) = try {
        deliver()
    } catch (_: PendingIntent.CanceledException) {
        throw NoticeProblem("notification_gone", GONE)
    }

    companion object {
        private const val REMEMBERED = 100
        private const val GONE = "알림이 사라졌거나 바뀌었습니다. phone_notifications로 다시 읽어 주세요"

        /** 사용자가 허용했고 시스템이 연결해 주었을 때만 있다. */
        @Volatile var current: NoticeService? = null
            private set

        fun component(context: Context) = ComponentName(context, NoticeService::class.java)
    }
}
