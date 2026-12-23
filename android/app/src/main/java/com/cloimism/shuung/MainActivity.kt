package com.cloimism.shuung

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.WindowInsets
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

class MainActivity : Activity() {
    private val handler = Handler(Looper.getMainLooper())
    private val registry by lazy { ShuungService.registry(this) }
    private lateinit var status: TextView
    private lateinit var toggle: Button
    private lateinit var pcs: LinearLayout
    private var shownPcs: List<RegisteredPc>? = null
    private var dialog: AlertDialog? = null
    private val refresh = object : Runnable {
        override fun run() {
            render()
            handler.postDelayed(this, 1000)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // 다른 앱의 창이 등록 허용 버튼을 가리거나 대신 누르게 하지 못하게 한다.
        window.setHideOverlayWindows(true)
        actionBar?.hide()
        val content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        content.addView(text("슈웅", 28f))
        status = text("", 16f)
        content.addView(status)
        toggle = button("") {
            val service = Intent(this, ShuungService::class.java)
            if (ShuungService.state == ShuungService.State.STOPPED) startForegroundService(service) else stopService(service)
        }
        content.addView(toggle)
        content.addView(button("개발자 옵션 열기") {
            runCatching { startActivity(Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS)) }
        })
        content.addView(text("등록한 PC", 20f))
        pcs = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        content.addView(pcs)
        content.addView(text("PC를 등록하려면 이 화면을 열어 둔 채 PC에서 등록을 시작해 주세요.", 14f))

        val scroll = ScrollView(this).also { it.addView(content) }
        val side = dp(24)
        scroll.setOnApplyWindowInsetsListener { view, insets ->
            val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            view.setPadding(side + bars.left, side + bars.top, side + bars.right, side + bars.bottom)
            insets
        }
        setContentView(scroll)

        if (Build.VERSION.SDK_INT >= 33) requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 0)
        if (savedInstanceState == null) startForegroundService(Intent(this, ShuungService::class.java))
    }

    override fun onResume() {
        super.onResume()
        refresh.run()
        ShuungService.gate.open { request -> handler.post { confirm(request) } }
    }

    override fun onPause() {
        ShuungService.gate.close()
        dialog?.dismiss()
        handler.removeCallbacks(refresh)
        super.onPause()
    }

    private fun confirm(request: RegistrationRequest) {
        if (request.answer.isDone) return
        val number = request.number.chunked(3).joinToString(" ")
        dialog = AlertDialog.Builder(this)
            .setTitle("이 PC를 등록할까요?")
            .setMessage("PC 이름: ${request.name}\n확인 번호: $number\n\nPC에 나온 번호와 같을 때만 허용해 주세요.")
            .setPositiveButton("허용") { _, _ -> request.answer.complete(true) }
            .setNegativeButton("거절") { _, _ -> request.answer.complete(false) }
            .setOnDismissListener { request.answer.complete(false) }
            .show()
        // PC가 요청을 거두거나 시간이 지나면 창도 닫는다.
        val shown = dialog
        request.answer.whenComplete { _, _ -> handler.post { shown?.dismiss() } }
    }

    private fun render() {
        val state = ShuungService.state
        toggle.text = if (state == ShuungService.State.STOPPED) "연결 대기 켜기" else "연결 대기 끄기"
        val debugging = when (AdbPortFinder.wirelessDebugging(this)) {
            true -> "무선 디버깅: 켜짐"
            false -> "무선 디버깅: 꺼짐. 개발자 옵션에서 켜 주세요"
            null -> "무선 디버깅: 상태를 읽을 수 없어요"
        }
        val lookup = when (ShuungService.lastLookup) {
            null, PortResult.WirelessDebuggingOff -> null
            is PortResult.Found -> "마지막 PC 요청: 포트를 알려 줬어요"
            PortResult.NoWifi -> "마지막 PC 요청: Wi-Fi에 연결돼 있지 않았어요"
            PortResult.NotFound -> "마지막 PC 요청: 포트를 찾지 못했어요. 무선 디버깅을 껐다 켜 주세요"
        }
        val text = listOfNotNull(state.text, debugging, lookup).joinToString("\n")
        // 같은 글자를 다시 쓰면 화면 읽기 도구에 변경 알림이 쌓인다.
        if (status.text.toString() != text) status.text = text

        val current = registry.all()
        if (current == shownPcs) return
        shownPcs = current
        pcs.removeAllViews()
        if (current.isEmpty()) pcs.addView(text("아직 없어요", 16f))
        current.forEach { pc ->
            pcs.addView(text(pc.name, 16f))
            pcs.addView(button("${pc.name} 등록 해제") { registry.remove(pc.address) })
        }
    }

    private fun text(value: String, size: Float) = TextView(this).apply {
        text = value
        textSize = size
        setPadding(0, dp(8), 0, dp(8))
    }

    private fun button(value: String, action: () -> Unit) = Button(this).apply {
        text = value
        setOnClickListener { action() }
    }

    private fun dp(value: Int) = (resources.displayMetrics.density * value).toInt()
}
