package com.cloimism.shuung

import android.content.SharedPreferences
import java.security.MessageDigest

/** 연결 코드 관련 계산. 코드는 PC가 만든 무작위 32바이트이고 휴대폰은 해시만 보관한다. */
object AccessCode {
    private val format = Regex("[a-f0-9]{64}")

    fun fromHeader(authorization: String?): String? =
        authorization?.removePrefix("Bearer ")?.takeIf { authorization.startsWith("Bearer ") && format.matches(it) }

    fun hash(code: String): String = sha256(code).joinToString("") { "%02x".format(it) }

    fun matches(code: String, storedHash: String): Boolean =
        MessageDigest.isEqual(hash(code).toByteArray(), storedHash.toByteArray())

    /** 양쪽 화면에 같은 값이 나오는지 사람이 비교하는 여섯 자리 확인 번호. */
    fun confirmNumber(code: String): String {
        val head = sha256("shuung-register:$code").take(4).fold(0L) { sum, byte -> sum * 256 + (byte.toInt() and 255) }
        return "%06d".format(head % 1_000_000)
    }

    private fun sha256(value: String) = MessageDigest.getInstance("SHA-256").digest(value.toByteArray())
}

data class RegisteredPc(val address: String, val name: String, val codeHash: String)

/** 등록한 PC 목록. PC의 Tailscale 주소를 키로, "이름 해시"를 값으로 저장한다. */
class PcRegistry(private val store: SharedPreferences) {
    fun find(address: String): RegisteredPc? {
        val (name, hash) = store.getString(address, null)?.split(' ')?.takeIf { it.size == 2 } ?: return null
        return RegisteredPc(address, name, hash)
    }

    fun all(): List<RegisteredPc> = store.all.keys.sorted().mapNotNull(::find)

    fun save(pc: RegisteredPc) = store.edit().putString(pc.address, "${pc.name} ${pc.codeHash}").apply()

    fun remove(address: String) = store.edit().remove(address).apply()
}
