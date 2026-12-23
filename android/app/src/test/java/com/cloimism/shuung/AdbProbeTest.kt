package com.cloimism.shuung

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.InetAddress
import java.net.ServerSocket
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.concurrent.thread

class AdbProbeTest {
    private val local = InetAddress.getByName("127.0.0.1")
    private val servers = mutableListOf<ServerSocket>()

    @After fun stop() = servers.forEach(ServerSocket::close)

    /** 인사 패킷(헤더 24바이트와 "host::")을 받으면 [answer]를 보내는 가짜 서비스. */
    private fun serve(answer: ByteArray): Int {
        val server = ServerSocket(0, 50, local).also(servers::add)
        thread(isDaemon = true) {
            runCatching {
                while (true) server.accept().use {
                    it.getInputStream().readNBytes(31)
                    it.getOutputStream().write(answer)
                }
            }
        }
        return server.localPort
    }

    private fun packet(command: Int) = ByteBuffer.allocate(24).order(ByteOrder.LITTLE_ENDIAN)
        .putInt(command).putInt(0x01000000).putInt(0).putInt(0).putInt(0).putInt(command.inv()).array()

    private val stls = packet(0x534c5453)

    @Test fun recognizesOnlyWirelessAdbd() {
        assertTrue(AdbProbe.isWirelessAdbd(local, serve(stls)))
        assertFalse("USB와 tcpip용 adbd의 인증 요청", AdbProbe.isWirelessAdbd(local, serve(packet(0x48545541))))
        assertFalse("다른 서비스", AdbProbe.isWirelessAdbd(local, serve("HTTP/1.1 400 Bad Request\r\n\r\n".toByteArray())))
        assertFalse("바로 끊는 서비스", AdbProbe.isWirelessAdbd(local, serve(ByteArray(0))))
    }

    @Test fun scanSkipsOtherServices() {
        val other = serve("HTTP/1.1 400 Bad Request\r\n\r\n".toByteArray())
        val adbd = serve(stls)
        assertEquals(adbd, AdbProbe.scan(local, minOf(other, adbd)..maxOf(other, adbd)))
        assertNull(AdbProbe.scan(local, other..other))
    }
}
