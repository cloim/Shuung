package com.cloimism.shuung

import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test
import java.net.Socket

class ShuungServerTest {
    private val code = "a1".repeat(32)
    private val pcs = mutableMapOf("127.0.0.1" to RegisteredPc("127.0.0.1", "office-pc", AccessCode.hash(code)))
    private val gate = RegistrationGate()
    private var lookups = 0
    private var result: PortResult = PortResult.Found(40001)
    private var tailnetPeer = true
    private var active = true
    private val server = ShuungServer(
        "127.0.0.1", 0, "SM-TEST", pcs::get, { pcs[it.address] = it }, gate, { tailnetPeer }, { active },
        { lookups++; result }
    ).apply { start(5000, true) }

    @After fun stop() = server.stop()

    private fun send(
        request: String = "GET /v1/adb-port",
        auth: String? = "Bearer $code",
        host: String = "127.0.0.1:${server.listeningPort}",
        extra: String = ""
    ): Pair<Int, JSONObject> = Socket("127.0.0.1", server.listeningPort).use { socket ->
        val authorization = auth?.let { "Authorization: $it\r\n" }.orEmpty()
        socket.getOutputStream().write("$request HTTP/1.1\r\nHost: $host\r\n$authorization$extra\r\n".toByteArray())
        val text = socket.getInputStream().readBytes().decodeToString()
        text.split(' ')[1].toInt() to JSONObject(text.substringAfter("\r\n\r\n"))
    }

    private fun assertRefused(status: Int, reason: String, answer: Pair<Int, JSONObject>) {
        assertEquals(status, answer.first)
        assertEquals(reason, answer.second.getString("reason"))
        assertFalse(answer.second.has("port"))
    }

    @Test fun tellsPortToRegisteredPc() {
        val (status, body) = send()
        assertEquals(200, status)
        assertEquals(40001, body.getInt("port"))
        assertEquals("SM-TEST", body.getString("model"))
    }

    @Test fun distinguishesPhoneProblems() {
        mapOf(
            PortResult.WirelessDebuggingOff to "wireless_debugging_off",
            PortResult.NoWifi to "no_wifi",
            PortResult.NotFound to "port_not_found"
        ).forEach { (value, reason) ->
            result = value
            assertRefused(503, reason, send())
        }
    }

    @Test fun rejectsBadCredentialsWithoutLookup() {
        listOf(null, "", "Bearer ", "Bearer ${"b2".repeat(32)}", "Bearer ${code.uppercase()}", "Bearer ${code}0", "Basic $code", code)
            .forEach { assertRefused(401, "bad_code", send(auth = it)) }
        pcs.clear()
        assertRefused(403, "not_registered", send())
        assertEquals(0, lookups)
    }

    @Test fun rejectsForeignHostOriginBodyAndPeers() {
        assertRefused(403, "forbidden", send(host = "phone.example.com:${server.listeningPort}"))
        assertRefused(403, "forbidden", send(host = "127.0.0.1"))
        assertRefused(403, "forbidden", send(extra = "Origin: http://example.com\r\n"))
        assertRefused(403, "forbidden", send(extra = "Transfer-Encoding: chunked\r\n"))
        assertRefused(403, "forbidden", send(extra = "Content-Length: 5\r\n"))
        tailnetPeer = false
        assertRefused(403, "forbidden", send())
        tailnetPeer = true
        active = false
        assertRefused(403, "forbidden", send())
        assertEquals(0, lookups)
    }

    @Test fun unknownRoutesAreNotFound() {
        assertRefused(404, "not_found", send("GET /"))
        assertRefused(404, "not_found", send("POST /v1/adb-port"))
        assertRefused(404, "not_found", send("GET /v1/register"))
    }

    private val name = "X-Shuung-Pc: home-pc\r\n"

    @Test fun registersOnlyAfterApproval() {
        pcs.clear()
        assertRefused(409, "screen_closed", send("POST /v1/register", extra = name))
        gate.open { it.answer.complete(false) }
        assertRefused(403, "denied", send("POST /v1/register", extra = name))
        assertNull(pcs["127.0.0.1"])

        var shown: RegistrationRequest? = null
        gate.open { shown = it; it.answer.complete(true) }
        assertEquals(200, send("POST /v1/register", extra = name).first)
        assertEquals("home-pc", shown?.name)
        assertEquals(AccessCode.confirmNumber(code), shown?.number)
        assertFalse("코드 원문은 저장하지 않는다", pcs.values.toString().contains(code))
        assertEquals(200, send().first)
    }

    @Test fun rejectsMalformedRegistration() {
        gate.open { it.answer.complete(true) }
        assertRefused(400, "bad_request", send("POST /v1/register"))
        assertRefused(400, "bad_request", send("POST /v1/register", extra = "X-Shuung-Pc: a b\r\n"))
        assertRefused(400, "bad_request", send("POST /v1/register", auth = "Bearer short", extra = name))
    }

    /** PC 쪽 Rust 테스트와 같은 값이어야 한다. */
    @Test fun confirmNumberMatchesPcImplementation() {
        assertEquals(CONFIRM_NUMBER, AccessCode.confirmNumber(code))
    }

    private companion object {
        const val CONFIRM_NUMBER = "485253"
    }
}
