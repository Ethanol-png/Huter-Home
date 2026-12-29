package huter.core

/** How much of the phone's traffic a WireGuard file sends through the tunnel. */
enum class Coverage { EVERYTHING, PART }

/**
 * Reads only what decides coverage. The WireGuard library parses and checks the
 * file itself; keys are never looked at here.
 */
fun coverage(config: String): Coverage {
    val values = mutableMapOf<String, MutableList<String>>()
    for (line in config.lineSequence()) {
        val entry = line.substringBefore('#').split('=', limit = 2)
        if (entry.size != 2) continue
        val key = entry[0].trim().lowercase()
        values.getOrPut(key) { mutableListOf() } += entry[1].split(',').map(String::trim).filter(String::isNotEmpty)
    }
    // Apps that are left out, or a list of the only apps let in, go around it.
    if (values["excludedapplications"]?.isNotEmpty() == true) return Coverage.PART
    if (values["includedapplications"]?.isNotEmpty() == true) return Coverage.PART

    val routes = values["allowedips"].orEmpty().toSet()
    val allV4 = "0.0.0.0/0" in routes || ("0.0.0.0/1" in routes && "128.0.0.0/1" in routes)
    val allV6 = "::/0" in routes || ("::/1" in routes && "8000::/1" in routes)
    // Android blocks IPv6 for a VPN that says nothing about it. One that gives
    // IPv6 an address, a server or a route but not all of it lets the rest by.
    val mentionsV6 = (values["address"].orEmpty() + values["dns"].orEmpty() + routes).any { ':' in it }
    return if (allV4 && (allV6 || !mentionsV6)) Coverage.EVERYTHING else Coverage.PART
}
