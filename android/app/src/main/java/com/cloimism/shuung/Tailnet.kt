package com.cloimism.shuung

import java.net.Inet4Address
import java.net.Inet6Address
import java.net.InetAddress

/** Tailscale 주소 판정. 서버를 열 주소는 여기서만 고른다. */
object Tailnet {
    private val v6Prefix = byteArrayOf(0xfd.toByte(), 0x7a, 0x11, 0x5c, 0xa1.toByte(), 0xe0.toByte())

    fun isTailnet(address: InetAddress): Boolean {
        val bytes = address.address
        return when (address) {
            is Inet4Address -> bytes[0].toInt() == 100 && (bytes[1].toInt() and 0xc0) == 64
            is Inet6Address -> bytes.copyOf(6).contentEquals(v6Prefix)
            else -> false
        }
    }

    /**
     * VPN 인터페이스 하나의 주소 목록에서 바인딩할 IPv4를 고른다.
     * 100.64.0.0/10은 통신사와 다른 VPN도 쓰므로 Tailscale 고유의 IPv6 대역이 함께 있어야 인정한다.
     */
    fun bindAddress(vpnAddresses: List<InetAddress>): Inet4Address? {
        if (vpnAddresses.none { it is Inet6Address && isTailnet(it) }) return null
        return vpnAddresses.filterIsInstance<Inet4Address>().firstOrNull(::isTailnet)
    }
}
