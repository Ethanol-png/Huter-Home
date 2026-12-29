package huter.core

import java.time.LocalDate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class CheckTest {
    private val today = LocalDate.of(2026, 12, 28)
    private val good = PhoneFacts(
        screenLock = true,
        encrypted = true,
        securityPatch = "2026-12-05",
        usbDebugging = false,
        wirelessDebugging = false,
        accessibilityApps = emptyList(),
        privateDns = PrivateDns.ENCRYPTED,
        wifi = Wifi.On(WifiSecurity.PASSWORD),
    )

    private fun status(facts: PhoneFacts, id: String) = check(facts, today).single { it.id == id }.status

    @Test
    fun nothingReadIsAllUnknownAndHasNoScore() {
        val findings = check(PhoneFacts(), today)
        assertEquals(setOf(Status.UNKNOWN), findings.map { it.status }.toSet())
        assertNull(overview(findings).score)
        assertEquals("Not checked", overview(findings).verdict)
    }

    @Test
    fun allGood() {
        val result = overview(check(good, today))
        assertEquals(100, result.score)
        assertEquals("Your phone is in good shape", result.verdict)
    }

    @Test
    fun oneUnknownIsNotCalledGoodShape() {
        val result = overview(check(good.copy(wifi = null), today))
        assertEquals("Good as far as Hüter could check", result.verdict)
    }

    @Test
    fun noScreenLockCapsTheScoreAndComesFirst() {
        val result = overview(check(good.copy(screenLock = false), today))
        assertEquals(49, result.score)
        assertEquals("lock", result.findings.first().id)
    }

    @Test
    fun oldAndUnreadablePatchDates() {
        assertEquals(Status.ATTENTION, status(good.copy(securityPatch = "2026-06-01"), "updates"))
        assertEquals(Status.URGENT, status(good.copy(securityPatch = "2025-01-01"), "updates"))
        assertEquals(Status.UNKNOWN, status(good.copy(securityPatch = "soon"), "updates"))
    }

    @Test
    fun debuggingNeedsAReadableAnswerToBeGood() {
        assertEquals(Status.ATTENTION, status(good.copy(wirelessDebugging = true), "debugging"))
        assertEquals(Status.UNKNOWN, status(good.copy(usbDebugging = null), "debugging"))
        // Older phones have no wireless debugging to read.
        assertEquals(Status.GOOD, status(good.copy(wirelessDebugging = null), "debugging"))
    }

    @Test
    fun openWifiNeedsAttention() {
        assertEquals(Status.ATTENTION, status(good.copy(wifi = Wifi.On(WifiSecurity.OPEN)), "wifi"))
    }
}
