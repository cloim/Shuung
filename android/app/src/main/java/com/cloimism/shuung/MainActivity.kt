package com.cloimism.shuung

import android.Manifest
import android.app.Activity
import android.app.Dialog
import android.app.NotificationManager
import android.content.Intent
import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
import android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS

class MainActivity : Activity() {
    private val handler = Handler(Looper.getMainLooper())
    private val registry by lazy { ShuungService.registry(this) }
    private lateinit var home: HomeView
    private var dialog: Dialog? = null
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
        home = HomeView(
            this,
            onStandby = {
                val service = Intent(this, ShuungService::class.java)
                if (ShuungService.state == ShuungService.State.STOPPED) startForegroundService(service) else stopService(service)
            },
            onDeveloper = { runCatching { startActivity(Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS)) } },
            onNotices = {
                val settings = Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS)
                    .putExtra(Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME, NoticeService.component(this).flattenToString())
                runCatching { startActivity(settings) }
            },
            onRemove = { registry.remove(it.address) }
        )
        setContentView(home.root)
        window.setDecorFitsSystemWindows(false)
        val dark = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        val lightBars = APPEARANCE_LIGHT_STATUS_BARS or APPEARANCE_LIGHT_NAVIGATION_BARS
        window.insetsController?.setSystemBarsAppearance(if (dark) 0 else lightBars, lightBars)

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
        val shown = registerDialog(this, request.name, request.number) { request.answer.complete(it) }
        dialog = shown
        shown.show()
        // PC가 요청을 거두거나 시간이 지나면 창도 닫는다.
        request.answer.whenComplete { _, _ -> handler.post { shown.dismiss() } }
    }

    private fun render() {
        val state = ShuungService.state
        val pcs = registry.all()
        val status = HomeStatus.of(
            state, AdbPortFinder.onWifi(this), AdbPortFinder.wirelessDebugging(this), ShuungService.lastLookup, pcs.isNotEmpty()
        )
        home.showNotices(getSystemService(NotificationManager::class.java).isNotificationListenerAccessGranted(NoticeService.component(this)))
        home.show(status, state != ShuungService.State.STOPPED, pcs)
    }
}
