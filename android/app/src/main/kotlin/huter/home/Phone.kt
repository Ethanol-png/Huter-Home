package huter.home

import android.accessibilityservice.AccessibilityServiceInfo
import android.app.KeyguardManager
import android.app.admin.DevicePolicyManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.wifi.WifiInfo
import android.os.Build
import android.provider.Settings
import android.view.accessibility.AccessibilityManager
import huter.core.Page
import huter.core.PhoneFacts
import huter.core.PrivateDns
import huter.core.Wifi
import huter.core.WifiSecurity

/** Reads what Android tells any app. Nothing here changes anything. */
object Phone {
    fun facts(context: Context): PhoneFacts = PhoneFacts(
        screenLock = read { context.getSystemService(KeyguardManager::class.java).isDeviceSecure },
        encrypted = read { encrypted(context) },
        securityPatch = Build.VERSION.SECURITY_PATCH.ifEmpty { null },
        usbDebugging = read { flag(context, Settings.Global.ADB_ENABLED) },
        wirelessDebugging = read { flag(context, "adb_wifi_enabled") },
        accessibilityApps = read { accessibilityApps(context) },
        privateDns = read { privateDns(context) },
        wifi = read { wifi(context) },
    )

    fun captivePortal(context: Context): Boolean = read {
        val connectivity = context.getSystemService(ConnectivityManager::class.java)
        wifiNetwork(connectivity)?.let {
            connectivity.getNetworkCapabilities(it)
                ?.hasCapability(NetworkCapabilities.NET_CAPABILITY_CAPTIVE_PORTAL)
        }
    } ?: false

    /** Anything that fails or is refused counts as not read. */
    private fun <T> read(block: () -> T?): T? = runCatching(block).getOrNull()

    private fun flag(context: Context, name: String): Boolean? =
        when (Settings.Global.getInt(context.contentResolver, name, -1)) {
            0 -> false
            1 -> true
            else -> null
        }

    private fun encrypted(context: Context): Boolean? =
        when (context.getSystemService(DevicePolicyManager::class.java).storageEncryptionStatus) {
            DevicePolicyManager.ENCRYPTION_STATUS_ACTIVE,
            DevicePolicyManager.ENCRYPTION_STATUS_ACTIVE_PER_USER,
            -> true
            DevicePolicyManager.ENCRYPTION_STATUS_INACTIVE -> false
            else -> null
        }

    private fun accessibilityApps(context: Context): List<String>? {
        val manager = context.getSystemService(AccessibilityManager::class.java)
        return manager.getEnabledAccessibilityServiceList(AccessibilityServiceInfo.FEEDBACK_ALL_MASK)
            .mapNotNull { it.resolveInfo?.serviceInfo?.applicationInfo }
            .filter { it.flags and ApplicationInfo.FLAG_SYSTEM == 0 }
            .map { context.packageManager.getApplicationLabel(it).toString() }
            .distinct()
    }

    /** The Wi-Fi itself, also while a VPN runs over it. */
    @Suppress("DEPRECATION")
    private fun wifiNetwork(connectivity: ConnectivityManager): Network? =
        connectivity.allNetworks.firstOrNull {
            val caps = connectivity.getNetworkCapabilities(it) ?: return@firstOrNull false
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) &&
                !caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)
        }

    private fun privateDns(context: Context): PrivateDns? {
        val connectivity = context.getSystemService(ConnectivityManager::class.java)
        val network = wifiNetwork(connectivity) ?: connectivity.activeNetwork ?: return null
        val link = connectivity.getLinkProperties(network) ?: return null
        return if (link.isPrivateDnsActive) PrivateDns.ENCRYPTED else PrivateDns.NOT_ENCRYPTED
    }

    private fun wifi(context: Context): Wifi? {
        val connectivity = context.getSystemService(ConnectivityManager::class.java)
        val network = wifiNetwork(connectivity) ?: return Wifi.NotOnWifi
        // Android 10 and 11 don't say how the Wi-Fi is protected.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return Wifi.On(WifiSecurity.UNKNOWN)
        val info = connectivity.getNetworkCapabilities(network)?.transportInfo as? WifiInfo ?: return null
        return Wifi.On(
            when (info.currentSecurityType) {
                WifiInfo.SECURITY_TYPE_OPEN -> WifiSecurity.OPEN
                WifiInfo.SECURITY_TYPE_OWE -> WifiSecurity.ENHANCED_OPEN
                WifiInfo.SECURITY_TYPE_WEP -> WifiSecurity.WEP
                WifiInfo.SECURITY_TYPE_UNKNOWN -> WifiSecurity.UNKNOWN
                else -> WifiSecurity.PASSWORD
            },
        )
    }

    /** Opens Android's own settings page, where the person makes the change. */
    fun open(context: Context, page: Page) = start(
        context,
        Intent(
            when (page) {
                Page.SECURITY -> Settings.ACTION_SECURITY_SETTINGS
                Page.UPDATE -> "android.settings.SYSTEM_UPDATE_SETTINGS"
                Page.DEVELOPER -> Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS
                Page.ACCESSIBILITY -> Settings.ACTION_ACCESSIBILITY_SETTINGS
                Page.PRIVATE_DNS -> Settings.ACTION_WIRELESS_SETTINGS
                Page.WIFI -> Settings.ACTION_WIFI_SETTINGS
            },
        ),
    )

    fun start(context: Context, intent: Intent) {
        try {
            context.startActivity(intent)
        } catch (_: ActivityNotFoundException) {
            context.startActivity(Intent(Settings.ACTION_SETTINGS))
        } catch (_: SecurityException) {
            context.startActivity(Intent(Settings.ACTION_SETTINGS))
        }
    }
}
