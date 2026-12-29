package huter.home

import android.content.Context
import com.wireguard.android.backend.GoBackend
import com.wireguard.android.backend.Tunnel
import com.wireguard.config.Config
import huter.core.Coverage
import huter.core.coverage
import java.io.File
import kotlin.concurrent.thread

/** What the VPN is doing right now. `null` means Android didn't say. */
data class VpnState(
    val wanted: Boolean,
    val coverage: Coverage?,
    val up: Boolean,
    val handshakeAge: Long?,
    val secondsSinceStart: Long,
    val alwaysOn: Boolean?,
    val blocksWithoutVpn: Boolean?,
)

/**
 * The travel mode tunnel, made by WireGuard's own library. Hüter has no
 * cryptography of its own here. Every call blocks, so none belongs on the
 * screen's thread.
 */
class TravelVpn(private val context: Context) {
    private val backend by lazy { GoBackend(context) }
    private val tunnel = object : Tunnel {
        override fun getName() = "travel"
        override fun onStateChange(newState: Tunnel.State) = Unit
    }

    // Holds a private key. It stays in the app's own storage, which other apps
    // can't read and which is left out of backups.
    private val file = File(context.filesDir, "travel.conf")
    private val prefs = context.getSharedPreferences("travel", Context.MODE_PRIVATE)
    private var startedAt = 0L

    var wanted: Boolean
        get() = prefs.getBoolean("wanted", false)
        private set(value) = prefs.edit().putBoolean("wanted", value).apply()

    /** Android starts the VPN itself when it is set to "always on". */
    fun listenForAlwaysOn() = GoBackend.setAlwaysOnCallback { thread { runCatching { up() } } }

    /** Keeps the file only if WireGuard can read it. */
    @Synchronized
    fun import(text: String) {
        Config.parse(text.byteInputStream())
        if (wanted) down()
        file.writeText(text)
    }

    @Synchronized
    fun remove() {
        down()
        file.delete()
    }

    @Synchronized
    fun up() {
        val config = file.inputStream().use(Config::parse)
        wanted = true
        startedAt = System.currentTimeMillis()
        backend.setState(tunnel, Tunnel.State.UP, config)
    }

    @Synchronized
    fun down() {
        wanted = false
        backend.setState(tunnel, Tunnel.State.DOWN, null)
    }

    @Synchronized
    fun state(): VpnState {
        val up = runCatching { backend.getState(tunnel) == Tunnel.State.UP }.getOrDefault(false)
        val answered = if (!up) {
            null
        } else {
            runCatching {
                val stats = backend.getStatistics(tunnel)
                stats.peers().mapNotNull { stats.peer(it)?.latestHandshakeEpochMillis() }
                    .filter { it > 0 }
                    .maxOrNull()
            }.getOrNull()
        }
        val now = System.currentTimeMillis()
        return VpnState(
            wanted = wanted,
            coverage = runCatching { coverage(file.readText()) }.getOrNull(),
            up = up,
            handshakeAge = answered?.let { (now - it) / 1000 },
            secondsSinceStart = (now - startedAt) / 1000,
            alwaysOn = if (up) runCatching { backend.isAlwaysOn }.getOrNull() else null,
            blocksWithoutVpn = if (up) runCatching { backend.isLockdownEnabled }.getOrNull() else null,
        )
    }
}
