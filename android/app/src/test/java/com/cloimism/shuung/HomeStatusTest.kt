package com.cloimism.shuung

import com.cloimism.shuung.HomeStatus.Action
import com.cloimism.shuung.HomeStatus.Picture
import com.cloimism.shuung.ShuungService.State
import org.junit.Assert.assertEquals
import org.junit.Test

class HomeStatusTest {
    private fun status(
        state: State = State.READY, wifi: Boolean = true, debugging: Boolean? = true,
        last: PortResult? = null, registered: Boolean = true
    ) = HomeStatus.of(state, wifi, debugging, last, registered)

    @Test
    fun readyOnlyWhenNothingIsLeftToDo() {
        assertEquals(Picture.READY, status().picture)
        assertEquals(Picture.READY, status(last = PortResult.Found(40000)).picture)
        // 지난 요청 때 Wi-Fi가 없었어도 지금 연결돼 있으면 쓸 수 있다.
        assertEquals(Picture.READY, status(last = PortResult.NoWifi).picture)
        assertEquals(Picture.ON, status(registered = false).picture)
        assertEquals(Picture.ON, status(debugging = null).picture)
    }

    @Test
    fun showsTheFirstThingToFix() {
        val everythingWrong = status(State.STOPPED, wifi = false, debugging = false, last = PortResult.NotFound, registered = false)
        assertEquals(Action.STANDBY, everythingWrong.action)
        assertEquals("Tailscale을 켜 주세요", status(State.WAITING_TAILSCALE, wifi = false, debugging = false).title)
        assertEquals("Wi-Fi에 연결해 주세요", status(wifi = false, debugging = false).title)
        assertEquals(Action.DEVELOPER, status(debugging = false, registered = false).action)
        assertEquals("무선 디버깅을 껐다 켜 주세요", status(last = PortResult.NotFound).title)
    }
}
