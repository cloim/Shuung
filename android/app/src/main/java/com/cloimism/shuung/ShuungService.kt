package com.cloimism.shuung

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import java.net.Inet4Address
import java.net.InetAddress
import java.net.NetworkInterface

/**
 * Tailscale이 연결된 동안에만 서버를 연다. Tailscale이 끊기거나 주소가 바뀌면 바로 닫고,
 * 다시 연결되면 새 주소로 연다.
 */
class ShuungService : Service() {
    private lateinit var worker: HandlerThread
    private lateinit var handler: Handler
    private lateinit var finder: AdbPortFinder
    private val vpnAddresses = mutableMapOf<Network, List<InetAddress>>()
    private val retry = Runnable { rebind() }
    private var server: ShuungServer? = null
    private var bound: Inet4Address? = null

    // worker 스레드에서만 호출된다.
    private val vpnCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onLinkPropertiesChanged(network: Network, link: LinkProperties) {
            vpnAddresses[network] = link.linkAddresses.map { it.address }
            rebind()
        }

        override fun onLost(network: Network) {
            vpnAddresses.remove(network)
            rebind()
        }
    }

    override fun onCreate() {
        super.onCreate()
        finder = AdbPortFinder(applicationContext)
        worker = HandlerThread("shuung").apply { start() }
        handler = Handler(worker.looper)
        getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel(CHANNEL, "PC 연결 대기", NotificationManager.IMPORTANCE_LOW))
        state = State.WAITING_TAILSCALE
        startForeground(
            NOTIFICATION, notification(),
            if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE else 0
        )
        val vpn = NetworkRequest.Builder().clearCapabilities().addTransportType(NetworkCapabilities.TRANSPORT_VPN).build()
        getSystemService(ConnectivityManager::class.java).registerNetworkCallback(vpn, vpnCallback, handler)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int = START_STICKY

    private fun rebind() {
        handler.removeCallbacks(retry)
        val address = vpnAddresses.values.firstNotNullOfOrNull(Tailnet::bindAddress)
        if (address == bound && server != null) return
        server?.stop()
        server = null
        bound = null
        if (address == null) return update(State.WAITING_TAILSCALE)

        val registry = registry(this)
        val next = ShuungServer(
            address.hostAddress!!, ShuungServer.PORT, Build.MODEL,
            findPc = registry::find,
            savePc = registry::save,
            gate = gate,
            isTailnetPeer = { Tailnet.isTailnet(InetAddress.getByName(it)) },
            isActive = { NetworkInterface.getByInetAddress(address) != null },
            lookup = { finder.find(address).also { lastLookup = it } }
        )
        try {
            next.start(5000, true)
            server = next
            bound = address
            update(State.READY)
        } catch (_: Exception) {
            // 주소가 인터페이스에 붙기 전이거나 포트가 쓰이는 중이면 잠시 뒤 다시 시도한다.
            next.stop()
            update(State.PORT_IN_USE)
            handler.postDelayed(retry, 2000)
        }
    }

    private fun update(next: State) {
        state = next
        getSystemService(NotificationManager::class.java).notify(NOTIFICATION, notification())
    }

    private fun notification(): Notification {
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setColor(getColor(R.color.icon_wall))
            .setContentTitle(state.text)
            .setContentIntent(open)
            .setOngoing(true)
            .build()
    }

    override fun onDestroy() {
        getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(vpnCallback)
        handler.removeCallbacksAndMessages(null)
        worker.quitSafely()
        worker.join()
        server?.stop()
        state = State.STOPPED
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    enum class State(val text: String) {
        STOPPED("PC 연결 대기를 껐습니다"),
        WAITING_TAILSCALE("Tailscale을 켜 주세요"),
        PORT_IN_USE("연결 대기를 다시 시도하고 있습니다"),
        READY("PC 연결을 기다리고 있습니다")
    }

    companion object {
        private const val CHANNEL = "standby"
        private const val NOTIFICATION = 1
        val gate = RegistrationGate()
        @Volatile var state = State.STOPPED
            private set
        @Volatile var lastLookup: PortResult? = null
            private set

        fun registry(context: Context) = PcRegistry(context.getSharedPreferences("pcs", Context.MODE_PRIVATE))
    }
}
