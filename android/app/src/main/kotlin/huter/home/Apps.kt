package huter.home

import android.Manifest
import android.app.admin.DevicePolicyManager
import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.provider.Settings

/** An app the person added, and what it may use. */
data class InstalledApp(val packageName: String, val name: String, val may: List<String>)

private val POWERS = listOf(
    "camera" to listOf(Manifest.permission.CAMERA),
    "microphone" to listOf(Manifest.permission.RECORD_AUDIO),
    "location" to listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION),
    "text messages" to listOf(Manifest.permission.READ_SMS, Manifest.permission.RECEIVE_SMS),
    "contacts" to listOf(Manifest.permission.READ_CONTACTS),
    "call history" to listOf(Manifest.permission.READ_CALL_LOG),
)

/** The person's own apps that can use something private, the most powerful first. */
fun installedApps(context: Context): List<InstalledApp> {
    val manager = context.packageManager
    val admins = context.getSystemService(DevicePolicyManager::class.java).activeAdmins
        .orEmpty().map { it.packageName }.toSet()
    val listeners = Settings.Secure.getString(context.contentResolver, "enabled_notification_listeners")
        .orEmpty().split(':').map { it.substringBefore('/') }.toSet()

    return manager.getInstalledPackages(PackageManager.GET_PERMISSIONS)
        .filter { info ->
            val app = info.applicationInfo ?: return@filter false
            app.flags and ApplicationInfo.FLAG_SYSTEM == 0 && info.packageName != context.packageName
        }
        .map { info ->
            val may = buildList {
                if (info.packageName in admins) add("manage the phone")
                if (info.packageName in listeners) add("read notifications")
                POWERS.forEach { (label, names) -> if (info.granted(names)) add(label) }
            }
            val name = info.applicationInfo?.let { manager.getApplicationLabel(it).toString() }
            InstalledApp(info.packageName, name ?: info.packageName, may)
        }
        .filter { it.may.isNotEmpty() }
        .sortedWith(compareByDescending<InstalledApp> { it.may.size }.thenBy { it.name.lowercase() })
}

private fun PackageInfo.granted(names: List<String>): Boolean {
    val asked = requestedPermissions ?: return false
    val flags = requestedPermissionsFlags ?: return false
    return asked.indices.any {
        asked[it] in names && flags[it] and PackageInfo.REQUESTED_PERMISSION_GRANTED != 0
    }
}
