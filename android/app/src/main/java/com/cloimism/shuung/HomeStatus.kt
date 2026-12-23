package com.cloimism.shuung

/** 화면 맨 위에 보일 한 가지. 쓸 수 있거나, 지금 할 일 하나다. */
data class HomeStatus(val title: String, val detail: String, val picture: Picture, val action: Action? = null) {
    /** 휴대폰 그림: 화면이 꺼짐, 켜짐, 켜져 있고 체크 표시가 보임 */
    enum class Picture { OFF, ON, READY }

    /** 이 상태를 풀 단추. 화면에서 가장 눈에 띄게 그린다. */
    enum class Action { STANDBY, DEVELOPER }

    companion object {
        /** 앞의 문제를 풀어야 뒤의 문제를 풀 수 있는 순서로 하나만 고른다. */
        fun of(
            state: ShuungService.State,
            wifi: Boolean,
            wirelessDebugging: Boolean?,
            lastLookup: PortResult?,
            registered: Boolean
        ): HomeStatus = when {
            state == ShuungService.State.STOPPED -> HomeStatus(
                "연결 대기가 꺼져 있습니다", "켜야 PC에서 이 휴대폰을 열 수 있습니다", Picture.OFF, Action.STANDBY
            )
            state == ShuungService.State.WAITING_TAILSCALE -> HomeStatus(
                "Tailscale을 켜 주세요", "Tailscale 앱에서 연결하면 바로 쓸 수 있게 바뀝니다", Picture.OFF
            )
            state == ShuungService.State.PORT_IN_USE -> HomeStatus(
                "잠시만 기다려 주세요", "연결 대기를 열지 못해 다시 시도하고 있습니다", Picture.OFF
            )
            // 이 휴대폰들은 Wi-Fi 없이는 무선 디버깅을 켤 수 없으므로 Wi-Fi를 먼저 알린다.
            !wifi -> HomeStatus(
                "Wi-Fi에 연결해 주세요", "Wi-Fi에 연결돼 있어야 PC에서 이 휴대폰을 열 수 있습니다", Picture.OFF
            )
            wirelessDebugging == false -> HomeStatus(
                "무선 디버깅을 켜 주세요", "개발자 옵션 안에 있습니다", Picture.OFF, Action.DEVELOPER
            )
            lastLookup == PortResult.NotFound -> HomeStatus(
                "무선 디버깅을 껐다 켜 주세요",
                "PC가 이 휴대폰을 찾지 못했습니다. 껐다 켠 뒤 PC에서 다시 확인해 주세요",
                Picture.OFF, Action.DEVELOPER
            )
            !registered -> HomeStatus(
                "PC를 등록해 주세요", "휴대폰은 준비됐습니다. PC의 슈웅에서 휴대폰 등록을 누르세요", Picture.ON
            )
            wirelessDebugging == null -> HomeStatus(
                "PC 연결을 기다립니다", "무선 디버깅이 켜져 있는지는 이 휴대폰에서 읽을 수 없습니다", Picture.ON
            )
            else -> HomeStatus("PC에서 쓸 수 있습니다", "PC의 슈웅에서 이 휴대폰을 여세요", Picture.READY)
        }
    }
}
