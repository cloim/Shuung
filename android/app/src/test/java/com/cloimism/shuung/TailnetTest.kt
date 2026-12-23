package com.cloimism.shuung

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.InetAddress

class TailnetTest {
    private fun ip(value: String) = InetAddress.getByName(value)

    @Test fun acceptsOnlyTailscaleRanges() {
        listOf("100.64.0.0", "100.100.1.2", "100.127.255.255", "fd7a:115c:a1e0::1", "fd7a:115c:a1e0:ffff::1")
            .forEach { assertTrue(it, Tailnet.isTailnet(ip(it))) }
        listOf("100.63.255.255", "100.128.0.0", "192.168.0.2", "10.0.0.1", "127.0.0.1", "0.0.0.0", "203.0.113.5",
            "::1", "::", "fe80::1", "fd7a:115c:a1e1::1", "2001:db8::1")
            .forEach { assertFalse(it, Tailnet.isTailnet(ip(it))) }
    }

    @Test fun bindsOnlyToTailscaleInterface() {
        val v4 = ip("100.64.0.10")
        assertEquals(v4, Tailnet.bindAddress(listOf(ip("fe80::1"), v4, ip("fd7a:115c:a1e0::a"))))
        assertNull("다른 VPN의 CGNAT 주소", Tailnet.bindAddress(listOf(v4)))
        assertNull("다른 VPN의 사설 주소", Tailnet.bindAddress(listOf(ip("10.8.0.2"), ip("fd7a:115c:a1e0::a"))))
        assertNull("VPN 없음", Tailnet.bindAddress(emptyList()))
    }
}
