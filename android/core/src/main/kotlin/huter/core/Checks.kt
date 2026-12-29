package huter.core

import java.time.LocalDate
import java.time.format.DateTimeParseException
import java.time.temporal.ChronoUnit

enum class WifiSecurity { OPEN, ENHANCED_OPEN, WEP, PASSWORD, UNKNOWN }

sealed interface Wifi {
    data object NotOnWifi : Wifi
    data class On(val security: WifiSecurity) : Wifi
}

/** How the phone looks up names. */
enum class PrivateDns { ENCRYPTED, NOT_ENCRYPTED }

/** What could be read from the phone. `null` means it could not be read. */
data class PhoneFacts(
    val screenLock: Boolean? = null,
    val encrypted: Boolean? = null,
    val securityPatch: String? = null,
    val usbDebugging: Boolean? = null,
    val wirelessDebugging: Boolean? = null,
    /** Names of apps that have an accessibility service on and did not come with the phone. */
    val accessibilityApps: List<String>? = null,
    val privateDns: PrivateDns? = null,
    val wifi: Wifi? = null,
)

private const val PATCH_OLD_DAYS = 120L
private const val PATCH_VERY_OLD_DAYS = 365L

fun check(facts: PhoneFacts, today: LocalDate): List<Finding> = listOf(
    screenLock(facts.screenLock),
    encryption(facts.encrypted),
    patch(facts.securityPatch, today),
    debugging(facts.usbDebugging, facts.wirelessDebugging),
    accessibility(facts.accessibilityApps),
    dns(facts.privateDns),
    wifi(facts.wifi),
)

private fun unknown(id: String, title: String, page: Page?) =
    Finding(id, Status.UNKNOWN, title, "This phone didn't say, so Hüter can't tell you.", page)

private fun screenLock(on: Boolean?) = when (on) {
    null -> unknown("lock", "Screen lock not checked", Page.SECURITY)
    true -> Finding("lock", Status.GOOD, "A screen lock is set", "Someone who picks up the phone can't just open it.", Page.SECURITY)
    false -> Finding("lock", Status.URGENT, "No screen lock", "Anyone who picks up this phone gets into everything on it. Set a PIN, password or fingerprint.", Page.SECURITY)
}

private fun encryption(on: Boolean?) = when (on) {
    null -> unknown("encryption", "Encryption not checked", Page.SECURITY)
    true -> Finding("encryption", Status.GOOD, "Storage is encrypted", "What is stored on the phone can't be read by taking it apart.")
    false -> Finding("encryption", Status.URGENT, "Storage is not encrypted", "Someone with the phone could read what is on it. Turn encryption on in the security settings.", Page.SECURITY)
}

private fun patch(patch: String?, today: LocalDate): Finding {
    val date = try {
        patch?.let(LocalDate::parse)
    } catch (_: DateTimeParseException) {
        null
    } ?: return unknown("updates", "Security updates not checked", Page.UPDATE)
    val days = ChronoUnit.DAYS.between(date, today)
    return when {
        days > PATCH_VERY_OLD_DAYS -> Finding("updates", Status.URGENT, "Security updates are over a year old", "The last one is from $patch. Look for an update. If there is none, the maker may have stopped, and it is time to think about a newer phone.", Page.UPDATE)
        days > PATCH_OLD_DAYS -> Finding("updates", Status.ATTENTION, "Security updates are behind", "The last one is from $patch. Look for an update.", Page.UPDATE)
        else -> Finding("updates", Status.GOOD, "Security updates are recent", "The last one is from $patch.", Page.UPDATE)
    }
}

private fun debugging(usb: Boolean?, wireless: Boolean?): Finding = when {
    usb == true || wireless == true -> Finding("debugging", Status.ATTENTION, "Debugging is on", "A computer you once allowed can control the phone. Turn it off in the developer options unless you are using it now.", Page.DEVELOPER)
    usb == false && wireless != true -> Finding("debugging", Status.GOOD, "Debugging is off", "A computer can't take control of the phone this way.", Page.DEVELOPER)
    else -> unknown("debugging", "Debugging not checked", Page.DEVELOPER)
}

private fun accessibility(apps: List<String>?): Finding = when {
    apps == null -> unknown("accessibility", "Accessibility apps not checked", Page.ACCESSIBILITY)
    apps.isEmpty() -> Finding("accessibility", Status.GOOD, "No added app can read your screen", "No app you added has an accessibility service on.", Page.ACCESSIBILITY)
    else -> Finding("accessibility", Status.ATTENTION, "Apps can read and tap your screen", "${apps.joinToString()}. This is normal for a screen reader or password manager. Turn off any you don't know.", Page.ACCESSIBILITY)
}

private fun dns(dns: PrivateDns?) = when (dns) {
    null -> unknown("dns", "Name look-ups not checked", Page.PRIVATE_DNS)
    PrivateDns.ENCRYPTED -> Finding("dns", Status.GOOD, "Name look-ups are encrypted", "Others on the network can't read which names the phone looks up.", Page.PRIVATE_DNS)
    PrivateDns.NOT_ENCRYPTED -> Finding("dns", Status.ATTENTION, "Name look-ups are not encrypted", "The network can see which sites you look up. Set \"Private DNS\" to Automatic or to a provider.", Page.PRIVATE_DNS)
}

private fun wifi(wifi: Wifi?): Finding = when (wifi) {
    null -> unknown("wifi", "Wi-Fi not checked", Page.WIFI)
    Wifi.NotOnWifi -> Finding("wifi", Status.GOOD, "Not on Wi-Fi", "There is no Wi-Fi to check right now.")
    is Wifi.On -> when (wifi.security) {
        WifiSecurity.OPEN -> Finding("wifi", Status.ATTENTION, "This Wi-Fi has no password", "People nearby can watch what isn't encrypted. Use travel mode.", Page.WIFI)
        WifiSecurity.WEP -> Finding("wifi", Status.ATTENTION, "This Wi-Fi's protection no longer works", "It uses WEP, which can be broken in minutes. Use travel mode or another network.", Page.WIFI)
        WifiSecurity.ENHANCED_OPEN -> Finding("wifi", Status.GOOD, "Open Wi-Fi, but encrypted", "Others nearby can't read it. Whoever runs the network still can see where you go, so travel mode still helps.", Page.WIFI)
        WifiSecurity.PASSWORD -> Finding("wifi", Status.GOOD, "This Wi-Fi has a password", "In a café or hotel many people know the password, so travel mode still helps.", Page.WIFI)
        WifiSecurity.UNKNOWN -> unknown("wifi", "Wi-Fi protection not checked", Page.WIFI)
    }
}
