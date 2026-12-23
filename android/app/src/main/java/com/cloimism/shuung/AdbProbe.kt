package com.cloimism.shuung

import java.io.IOException
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * 자기 주소의 포트에 ADB 인사 패킷을 보내 무선 디버깅 포트인지 확인한다.
 *
 * mDNS로 찾지 않는 이유: Android 12에서는 mDNS를 쓰는 앱이 없으면 mdnsd가 종료되고, 그때 사라진 adbd 항목은
 * 무선 디버깅을 껐다 켜기 전까지 돌아오지 않는다. 자기 주소만 확인하므로 다른 기기의 포트와 섞이지도 않는다.
 */
object AdbProbe {
    private const val CNXN = 0x4e584e43
    private const val STLS = 0x534c5453
    private const val HEADER = 24

    /** adbd는 Linux의 임시 포트 범위에서 포트를 받는다. */
    private val ephemeral = 32768..60999

    /** 무선 디버깅용 adbd만 인사에 TLS 요청(STLS)으로 답한다. 인증 전 단계라 휴대폰에 확인 창이 뜨지 않는다. */
    fun isWirelessAdbd(address: InetAddress, port: Int): Boolean = try {
        Socket().use { socket ->
            socket.connect(InetSocketAddress(address, port), 500)
            socket.soTimeout = 1000
            socket.getOutputStream().write(hello)
            val answer = ByteArray(HEADER)
            var size = 0
            while (size < HEADER) {
                val read = socket.getInputStream().read(answer, size, HEADER - size)
                if (read < 0) return false
                size += read
            }
            val header = ByteBuffer.wrap(answer).order(ByteOrder.LITTLE_ENDIAN)
            header.getInt(0) == STLS && header.getInt(20) == STLS.inv()
        }
    } catch (_: Exception) {
        false
    }

    /**
     * 이미 쓰이는 포트에만 인사를 보낸다. Android에서는 접속 시도가 느려서(포트마다 수 ms)
     * 먼저 바인딩이 되는지로 빈 포트를 걸러 낸다.
     */
    fun scan(address: InetAddress, ports: IntRange = ephemeral): Int? =
        ports.asSequence().filter { inUse(address, it) }.firstOrNull { isWirelessAdbd(address, it) }

    private fun inUse(address: InetAddress, port: Int): Boolean = try {
        Socket().use { it.bind(InetSocketAddress(address, port)) }
        false
    } catch (_: IOException) {
        true
    }

    private val hello: ByteArray = "host::\u0000".toByteArray().let { banner ->
        ByteBuffer.allocate(HEADER + banner.size).order(ByteOrder.LITTLE_ENDIAN)
            .putInt(CNXN).putInt(0x01000001).putInt(1024 * 1024)
            .putInt(banner.size).putInt(banner.sumOf { it.toInt() }).putInt(CNXN.inv())
            .put(banner).array()
    }
}
