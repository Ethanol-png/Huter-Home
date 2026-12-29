package huter.core

/** What travel mode can say, from worst to best. */
enum class Travel(val title: String, val means: String) {
    OFF("Travel mode is off", "Turn it on before you use Wi-Fi you don't run."),
    NEEDS_VPN("Public Wi-Fi is not covered", "Travel mode needs a VPN to protect your traffic. Add your home VPN, or a WireGuard file from a provider."),
    SIGN_IN("Sign in to this Wi-Fi first", "The network wants you to accept its page first. If the page won't open, turn travel mode off, sign in, and turn it on again."),
    DOWN("Not protected", "The VPN is not running. Turn travel mode off and on again."),
    CONNECTING("Not protected yet", "Waiting for an answer from the other end of the VPN."),
    NO_ANSWER("Not protected: the VPN gets no answer", "The other end has not replied. This network may block it, or the address at home has changed."),
    PARTLY("Only partly protected", "This VPN file sends only some traffic through the tunnel. The rest goes over the Wi-Fi as usual."),
    PROTECTED("Public Wi-Fi can't read your traffic", "Everything goes through the encrypted tunnel to the other end."),
}

data class TravelFacts(
    val wanted: Boolean,
    /** `null` when no VPN file has been added. */
    val coverage: Coverage?,
    val tunnelUp: Boolean = false,
    /** Seconds since the other end last answered, `null` if it never did. */
    val handshakeAge: Long? = null,
    val secondsSinceStart: Long = 0,
    val captivePortal: Boolean = false,
)

/** WireGuard drops a session that old, so an older answer proves nothing. */
const val HANDSHAKE_FRESH_SECONDS = 180L
private const val PATIENCE_SECONDS = 15L

fun travel(f: TravelFacts): Travel {
    if (!f.wanted) return Travel.OFF
    if (f.coverage == null) return Travel.NEEDS_VPN
    if (f.captivePortal) return Travel.SIGN_IN
    if (!f.tunnelUp) return Travel.DOWN
    if (f.handshakeAge == null || f.handshakeAge > HANDSHAKE_FRESH_SECONDS) {
        return if (f.secondsSinceStart < PATIENCE_SECONDS) Travel.CONNECTING else Travel.NO_ANSWER
    }
    return if (f.coverage == Coverage.EVERYTHING) Travel.PROTECTED else Travel.PARTLY
}
