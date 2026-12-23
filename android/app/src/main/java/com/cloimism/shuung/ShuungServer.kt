package com.cloimism.shuung

import fi.iki.elonen.NanoHTTPD
import org.json.JSONObject

/**
 * 등록한 PC에 무선 디버깅 포트를 알려 주는 HTTP 서버. Tailscale 주소 하나에만 바인딩한다.
 * 전송 구간은 Tailscale(WireGuard)이 암호화한다.
 */
class ShuungServer(
    host: String,
    port: Int,
    private val model: String,
    private val findPc: (String) -> RegisteredPc?,
    private val savePc: (RegisteredPc) -> Unit,
    private val gate: RegistrationGate,
    private val isTailnetPeer: (String) -> Boolean,
    private val isActive: () -> Boolean,
    private val lookup: () -> PortResult
) : NanoHTTPD(host, port) {

    override fun serve(session: IHTTPSession): Response {
        val headers = session.headers
        // 브라우저를 거친 요청(DNS rebinding, 다른 출처)과 본문이 있는 요청은 받지 않는다.
        if (headers["host"] != "$hostname:$listeningPort" || "origin" in headers || "transfer-encoding" in headers ||
            headers["content-length"].let { it != null && it != "0" } ||
            !isTailnetPeer(session.remoteIpAddress) || !isActive()
        ) return refuse(Response.Status.FORBIDDEN, "forbidden")
        return when {
            session.uri == "/v1/adb-port" && session.method == Method.GET -> adbPort(session)
            session.uri == "/v1/register" && session.method == Method.POST -> register(session)
            else -> refuse(Response.Status.NOT_FOUND, "not_found")
        }
    }

    private fun adbPort(session: IHTTPSession): Response {
        val pc = findPc(session.remoteIpAddress) ?: return refuse(Response.Status.FORBIDDEN, "not_registered")
        val code = AccessCode.fromHeader(session.headers["authorization"])
        if (code == null || !AccessCode.matches(code, pc.codeHash)) {
            return refuse(Response.Status.UNAUTHORIZED, "bad_code")
        }
        return when (val result = lookup()) {
            is PortResult.Found -> respond(Response.Status.OK, JSONObject().put("port", result.port).put("model", model))
            PortResult.WirelessDebuggingOff -> refuse(Response.Status.SERVICE_UNAVAILABLE, "wireless_debugging_off")
            PortResult.NoWifi -> refuse(Response.Status.SERVICE_UNAVAILABLE, "no_wifi")
            PortResult.NotFound -> refuse(Response.Status.SERVICE_UNAVAILABLE, "port_not_found")
        }
    }

    private fun register(session: IHTTPSession): Response {
        val code = AccessCode.fromHeader(session.headers["authorization"])
        val name = session.headers["x-shuung-pc"].orEmpty()
        if (code == null || !pcName.matches(name)) return refuse(Response.Status.BAD_REQUEST, "bad_request")
        val address = session.remoteIpAddress
        return when (gate.ask(RegistrationRequest(address, name, AccessCode.confirmNumber(code)))) {
            RegistrationAnswer.APPROVED -> {
                savePc(RegisteredPc(address, name, AccessCode.hash(code)))
                respond(Response.Status.OK, JSONObject().put("model", model))
            }
            RegistrationAnswer.DENIED -> refuse(Response.Status.FORBIDDEN, "denied")
            RegistrationAnswer.TIMEOUT -> refuse(Response.Status.REQUEST_TIMEOUT, "timeout")
            RegistrationAnswer.SCREEN_CLOSED -> refuse(Response.Status.CONFLICT, "screen_closed")
            RegistrationAnswer.BUSY -> refuse(Response.Status.CONFLICT, "busy")
        }
    }

    private fun refuse(status: Response.Status, reason: String) = respond(status, JSONObject().put("reason", reason))

    private fun respond(status: Response.Status, body: JSONObject): Response =
        newFixedLengthResponse(status, "application/json; charset=utf-8", body.toString()).apply {
            closeConnection(true)
            addHeader("Cache-Control", "no-store")
            addHeader("X-Content-Type-Options", "nosniff")
        }

    companion object {
        /** NotiFlow는 8186과 8187을 쓴다. */
        const val PORT = 8297
        private val pcName = Regex("[A-Za-z0-9-]{1,63}")
    }
}
