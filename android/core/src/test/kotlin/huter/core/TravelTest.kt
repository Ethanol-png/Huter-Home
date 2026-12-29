package huter.core

import kotlin.test.Test
import kotlin.test.assertEquals

class TravelTest {
    // The shape of the file the home router's QR code holds, without keys.
    private fun file(allowed: String, extra: String = "", address: String = "10.9.0.2/32") =
        "[Interface]\nAddress = $address\nDNS = 10.9.0.1\n$extra\n[Peer]\nAllowedIPs = $allowed\n"

    @Test
    fun coverageOfAFile() {
        assertEquals(Coverage.EVERYTHING, coverage(file("0.0.0.0/0, ::/0")))
        assertEquals(Coverage.EVERYTHING, coverage(file("0.0.0.0/0")))
        assertEquals(Coverage.PART, coverage(file("192.168.1.0/24, 10.9.0.1/32")))
        assertEquals(Coverage.PART, coverage(file("0.0.0.0/0", address = "10.9.0.2/32, fd00::2/128")))
        assertEquals(Coverage.PART, coverage(file("0.0.0.0/0", extra = "ExcludedApplications = com.example")))
        assertEquals(Coverage.PART, coverage(file("# 0.0.0.0/0")))
    }

    private val up = TravelFacts(
        wanted = true,
        coverage = Coverage.EVERYTHING,
        tunnelUp = true,
        handshakeAge = 5,
        secondsSinceStart = 60,
    )

    @Test
    fun protectedOnlyWithARecentAnswerAndAllTraffic() {
        assertEquals(Travel.PROTECTED, travel(up))
        assertEquals(Travel.PARTLY, travel(up.copy(coverage = Coverage.PART)))
        assertEquals(Travel.CONNECTING, travel(up.copy(handshakeAge = null, secondsSinceStart = 3)))
        assertEquals(Travel.NO_ANSWER, travel(up.copy(handshakeAge = null)))
        assertEquals(Travel.NO_ANSWER, travel(up.copy(handshakeAge = 600)))
        assertEquals(Travel.DOWN, travel(up.copy(tunnelUp = false)))
        assertEquals(Travel.SIGN_IN, travel(up.copy(captivePortal = true)))
        assertEquals(Travel.NEEDS_VPN, travel(up.copy(coverage = null)))
        assertEquals(Travel.OFF, travel(up.copy(wanted = false)))
    }
}
