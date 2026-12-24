package com.cloimism.shuung

import android.app.Dialog
import android.content.Context
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView

/** 메인 화면. 받은 상태를 그리기만 한다. */
class HomeView(
    context: Context,
    onStandby: () -> Unit,
    onDeveloper: () -> Unit,
    onNotices: () -> Unit,
    private val onRemove: (RegisteredPc) -> Unit
) {
    val root: View = LayoutInflater.from(context).inflate(R.layout.home, null)
    private val title = root.findViewById<TextView>(R.id.title)
    private val detail = root.findViewById<TextView>(R.id.detail)
    private val phone = root.findViewById<ImageView>(R.id.phone)
    private val standby = root.findViewById<Button>(R.id.standby)
    private val developer = root.findViewById<Button>(R.id.developer)
    private val notices = root.findViewById<View>(R.id.notices)
    private val pcs = root.findViewById<LinearLayout>(R.id.pcs)
    private var shown: Triple<HomeStatus, Boolean, List<RegisteredPc>>? = null

    init {
        standby.setOnClickListener { onStandby() }
        developer.setOnClickListener { onDeveloper() }
        root.findViewById<Button>(R.id.allow_notices).setOnClickListener { onNotices() }
        val sections = listOf(R.id.wall, R.id.wood, R.id.paper).map { root.findViewById<View>(it) }
        val before = sections.map { intArrayOf(it.paddingLeft, it.paddingTop, it.paddingRight, it.paddingBottom) }
        // 배경은 화면 끝까지 칠하고 내용만 상태 표시줄, 내비게이션 바, 카메라 구멍을 피한다.
        val statusBar = root.findViewById<View>(R.id.status_bar)
        root.setOnApplyWindowInsetsListener { _, insets ->
            val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            statusBar.layoutParams = statusBar.layoutParams.apply { height = bars.top }
            sections.forEachIndexed { index, section ->
                val (left, top, right, bottom) = before[index]
                section.setPadding(
                    left + bars.left, top + if (section.id == R.id.wall) bars.top else 0,
                    right + bars.right, bottom + if (section.id == R.id.paper) bars.bottom else 0
                )
            }
            insets
        }
    }

    fun show(status: HomeStatus, standingBy: Boolean, registered: List<RegisteredPc>) {
        // 같은 내용을 다시 쓰면 화면 읽기 도구에 변경 알림이 쌓인다.
        val next = Triple(status, standingBy, registered)
        if (next == shown) return
        val samePcs = shown?.third == registered
        shown = next
        title.text = status.title
        detail.text = status.detail
        phone.setImageResource(
            when (status.picture) {
                HomeStatus.Picture.OFF -> R.drawable.phone_off
                HomeStatus.Picture.ON -> R.drawable.phone_on
                HomeStatus.Picture.READY -> R.drawable.phone_ready
            }
        )
        standby.text = if (standingBy) "연결 대기 끄기" else "연결 대기 켜기"
        emphasize(standby, status.action == HomeStatus.Action.STANDBY)
        emphasize(developer, status.action == HomeStatus.Action.DEVELOPER)
        // 할 일이 개발자 옵션이면 그 단추를 위에 둔다.
        val wood = developer.parent as LinearLayout
        val first = if (status.action == HomeStatus.Action.DEVELOPER) developer else standby
        if (wood.getChildAt(0) !== first) {
            wood.removeView(first)
            wood.addView(first, 0)
        }
        val gap = (10 * wood.resources.displayMetrics.density).toInt()
        listOf(standby, developer).forEach {
            it.layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = if (it === first) 0 else gap }
        }
        if (!samePcs) showPcs(registered)
    }

    /** 이미 허용했으면 안내를 보이지 않는다. */
    fun showNotices(allowed: Boolean) {
        notices.visibility = if (allowed) View.GONE else View.VISIBLE
    }

    private fun emphasize(button: Button, important: Boolean) {
        button.setBackgroundResource(if (important) R.drawable.button_filled else R.drawable.button_quiet_wood)
        button.setTextColor(button.context.getColor(if (important) R.color.on_key else R.color.on_wood))
    }

    private fun showPcs(registered: List<RegisteredPc>) {
        pcs.removeAllViews()
        val inflater = LayoutInflater.from(pcs.context)
        if (registered.isEmpty()) {
            inflater.inflate(R.layout.no_pc, pcs)
            return
        }
        registered.forEach { pc ->
            val row = inflater.inflate(R.layout.pc, pcs, false)
            row.findViewById<TextView>(R.id.name).text = pc.name
            row.findViewById<Button>(R.id.remove).apply {
                contentDescription = "${pc.name} 등록 해제"
                setOnClickListener { onRemove(pc) }
            }
            pcs.addView(row)
        }
    }
}

/** 등록을 허용할지 묻는 창. 어떻게 닫히든 허용을 누르지 않았으면 거절이다. */
fun registerDialog(context: Context, name: String, number: String, answer: (Boolean) -> Unit): Dialog =
    Dialog(context, R.style.Shuung_Dialog).apply {
        setContentView(R.layout.register)
        findViewById<TextView>(R.id.name).text = name
        findViewById<TextView>(R.id.number).apply {
            text = number.chunked(3).joinToString(" ")
            // 큰 수로 읽지 않고 한 자리씩 읽게 한다.
            contentDescription = "확인 번호 " + number.toList().joinToString(" ")
        }
        findViewById<Button>(R.id.allow).setOnClickListener { answer(true); dismiss() }
        findViewById<Button>(R.id.deny).setOnClickListener { answer(false); dismiss() }
        setOnDismissListener { answer(false) }
        val metrics = context.resources.displayMetrics
        val widest = (480 * metrics.density).toInt()
        window?.setLayout(minOf(metrics.widthPixels, widest), ViewGroup.LayoutParams.WRAP_CONTENT)
    }
