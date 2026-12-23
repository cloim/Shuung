package com.cloimism.shuung

import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import java.util.concurrent.atomic.AtomicReference

class RegistrationRequest(val address: String, val name: String, val number: String) {
    val answer = CompletableFuture<Boolean>()
}

enum class RegistrationAnswer { APPROVED, DENIED, TIMEOUT, SCREEN_CLOSED, BUSY }

/** PC 등록은 슈웅 화면이 열려 있을 때만 받고, 사용자가 화면에서 허용해야 끝난다. */
class RegistrationGate(private val timeoutSeconds: Long = 90) {
    @Volatile private var screen: ((RegistrationRequest) -> Unit)? = null
    private val pending = AtomicReference<RegistrationRequest?>()

    fun open(show: (RegistrationRequest) -> Unit) { screen = show }

    fun close() {
        screen = null
        pending.get()?.answer?.complete(false)
    }

    fun ask(request: RegistrationRequest): RegistrationAnswer {
        val show = screen ?: return RegistrationAnswer.SCREEN_CLOSED
        if (!pending.compareAndSet(null, request)) return RegistrationAnswer.BUSY
        return try {
            show(request)
            // 띄우는 사이에 화면이 닫혔으면 close()가 이 요청을 못 봤을 수 있다.
            if (screen == null) request.answer.complete(false)
            if (request.answer.get(timeoutSeconds, TimeUnit.SECONDS)) RegistrationAnswer.APPROVED
            else RegistrationAnswer.DENIED
        } catch (_: TimeoutException) {
            // 만료와 동시에 누른 '허용'이 뒤늦게 반영되지 않도록 요청을 끝낸다.
            request.answer.complete(false)
            RegistrationAnswer.TIMEOUT
        } finally {
            pending.set(null)
        }
    }
}
