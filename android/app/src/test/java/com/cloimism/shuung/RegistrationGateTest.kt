package com.cloimism.shuung

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CompletableFuture
import java.util.concurrent.CountDownLatch

class RegistrationGateTest {
    private fun request() = RegistrationRequest("100.64.0.1", "office-pc", "000000")

    @Test fun answersFollowTheUser() {
        val gate = RegistrationGate()
        assertEquals(RegistrationAnswer.SCREEN_CLOSED, gate.ask(request()))
        gate.open { it.answer.complete(true) }
        assertEquals(RegistrationAnswer.APPROVED, gate.ask(request()))
        gate.open { it.answer.complete(false) }
        assertEquals(RegistrationAnswer.DENIED, gate.ask(request()))
    }

    @Test fun closingTheScreenDeniesAndSecondRequestIsBusy() {
        val gate = RegistrationGate()
        val shown = CountDownLatch(1)
        gate.open { shown.countDown() }
        val first = CompletableFuture.supplyAsync { gate.ask(request()) }
        shown.await()
        assertEquals(RegistrationAnswer.BUSY, gate.ask(request()))
        gate.close()
        assertEquals(RegistrationAnswer.DENIED, first.get())
    }

    @Test fun lateApprovalAfterTimeoutIsIgnored() {
        val gate = RegistrationGate(timeoutSeconds = 0)
        gate.open { }
        val request = request()
        assertEquals(RegistrationAnswer.TIMEOUT, gate.ask(request))
        assertFalse(request.answer.complete(true))
        assertTrue(request.answer.isDone)
    }
}
