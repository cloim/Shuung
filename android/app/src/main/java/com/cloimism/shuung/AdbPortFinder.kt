package com.cloimism.shuung

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.provider.Settings
import java.net.InetAddress

sealed interface PortResult {
    data class Found(val port: Int) : PortResult
    data object WirelessDebuggingOff : PortResult
    data object NoWifi : PortResult
    data object NotFound : PortResult
}

/** 이 휴대폰의 무선 디버깅 포트를 찾는다. 지난번 포트가 그대로면 다시 훑지 않는다. */
class AdbPortFinder(private val context: Context) {
    private var last: Int? = null

    /** 작업 스레드에서 호출한다. */
    @Synchronized
    fun find(tailscale: InetAddress): PortResult {
        if (wirelessDebugging(context) == false) {
            // Android 12는 Wi-Fi가 끊기면 무선 디버깅 스위치를 끄고, Wi-Fi 없이는 다시 켜지 못하게 한다.
            return if (onWifi(context)) PortResult.WirelessDebuggingOff else PortResult.NoWifi
        }
        val port = last?.takeIf { AdbProbe.isWirelessAdbd(tailscale, it) } ?: AdbProbe.scan(tailscale)
        last = port
        return when {
            port != null -> PortResult.Found(port)
            onWifi(context) -> PortResult.NotFound
            // Android 17은 Wi-Fi가 끊기면 스위치는 켜 둔 채 adbd의 수신만 멈추고, Wi-Fi가 돌아오면 새 포트로 다시 연다.
            else -> PortResult.NoWifi
        }
    }

    companion object {
        @Suppress("DEPRECATION")
        fun onWifi(context: Context): Boolean {
            val connectivity = context.getSystemService(ConnectivityManager::class.java)
            return connectivity.allNetworks.any { network ->
                connectivity.getNetworkCapabilities(network)?.let {
                    it.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) &&
                        it.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
                } == true
            }
        }

        /** 무선 디버깅 스위치 상태. 기기에서 읽지 못하게 하면 null이다. */
        fun wirelessDebugging(context: Context): Boolean? = runCatching {
            Settings.Global.getInt(context.contentResolver, "adb_wifi_enabled", 0) == 1
        }.getOrNull()
    }
}
