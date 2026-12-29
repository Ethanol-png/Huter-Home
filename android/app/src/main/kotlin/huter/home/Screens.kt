package huter.home

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.net.VpnService
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import huter.core.Status
import huter.core.Travel
import huter.core.TravelFacts
import huter.core.check
import huter.core.overview
import huter.core.travel
import java.time.LocalDate
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// The same colours as web/design-system.
private val Ink = Color(0xFF0B0B0C)
private val Accent = Color(0xFFFFD400)
private val Danger = Color(0xFFFF6B61)
private val Fine = Color(0xFF5FD38D)
private val Quiet = Color(0xFFC9C9CC)

private val colors = darkColorScheme(
    primary = Accent,
    onPrimary = Ink,
    background = Ink,
    surface = Ink,
    surfaceContainer = Color(0xFF161619),
    surfaceContainerHighest = Color(0xFF1A1A1E),
    secondaryContainer = Color(0xFF2B2B30),
)

private val tabs = listOf("Check" to "✓", "Travel" to "✈", "Apps" to "▦")

@Composable
fun HuterScreen(vpn: TravelVpn) = MaterialTheme(colorScheme = colors) {
    var tab by rememberSaveable { mutableIntStateOf(0) }
    Scaffold(
        bottomBar = {
            NavigationBar {
                tabs.forEachIndexed { index, (label, icon) ->
                    NavigationBarItem(
                        selected = tab == index,
                        onClick = { tab = index },
                        icon = { Text(icon) },
                        label = { Text(label) },
                    )
                }
            }
        },
    ) { padding ->
        val modifier = Modifier.fillMaxSize().padding(padding)
        when (tab) {
            0 -> CheckTab(modifier)
            1 -> TravelTab(vpn, modifier)
            else -> AppsTab(modifier)
        }
    }
}

/** Reads again every few seconds, so a change made in settings shows on return. */
@Composable
private fun <T> watch(vararg keys: Any, every: Long = 3000, read: () -> T): T? =
    produceState<T?>(null, *keys) {
        while (true) {
            value = withContext(Dispatchers.IO) { read() }
            delay(every)
        }
    }.value

@Composable
private fun Page(modifier: Modifier, content: androidx.compose.foundation.lazy.LazyListScope.() -> Unit) =
    LazyColumn(
        modifier,
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        content = content,
    )

@Composable
private fun Block(content: @Composable () -> Unit) = Card(Modifier.fillMaxWidth()) {
    Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) { content() }
}

@Composable
private fun CheckTab(modifier: Modifier) {
    val context = LocalContext.current
    val result = watch { overview(check(Phone.facts(context), LocalDate.now())) }
    Page(modifier) {
        item {
            Text(result?.score?.toString() ?: "–", style = MaterialTheme.typography.displayLarge, color = Accent)
            Text(result?.verdict ?: "Checking…", style = MaterialTheme.typography.titleLarge)
        }
        items(result?.findings.orEmpty(), key = { it.id }) { finding ->
            Block {
                val (mark, color) = when (finding.status) {
                    Status.GOOD -> "Good" to Fine
                    Status.ATTENTION -> "Look at this" to Accent
                    Status.URGENT -> "Urgent" to Danger
                    Status.UNKNOWN -> "Not checked" to Quiet
                }
                Text(mark, color = color, style = MaterialTheme.typography.labelLarge)
                Text(finding.title, style = MaterialTheme.typography.titleMedium)
                Text(finding.means, color = Quiet)
                finding.page?.let { page ->
                    TextButton(onClick = { Phone.open(context, page) }) { Text("Open settings") }
                }
            }
        }
    }
}

@Composable
private fun TravelTab(vpn: TravelVpn, modifier: Modifier) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var changes by remember { mutableIntStateOf(0) }
    var problem by remember { mutableStateOf<String?>(null) }
    val state = watch(changes, every = 2000) { vpn.state() to Phone.captivePortal(context) }

    fun run(failure: String, action: () -> Unit) {
        scope.launch {
            problem = withContext(Dispatchers.IO) { runCatching(action).exceptionOrNull() }
                // The library's errors can quote the file, which holds a key.
                ?.let { failure }
            changes++
        }
    }
    val import = { text: String -> run("That isn't a WireGuard file Hüter can read.") { vpn.import(text) } }
    val start = { run("The VPN couldn't start. Check the file, and that the home address still exists.") { vpn.up() } }

    val consent = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        if (it.resultCode == Activity.RESULT_OK) start()
    }
    val scan = rememberLauncherForActivityResult(ScanContract()) { it.contents?.let(import) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let {
            val text = readSmall(context, it)
            if (text == null) problem = "Hüter couldn't read that file." else import(text)
        }
    }

    Page(modifier) {
        val (current, portal) = state ?: return@Page
        val mode = travel(
            TravelFacts(
                wanted = current.wanted,
                coverage = current.coverage,
                tunnelUp = current.up,
                handshakeAge = current.handshakeAge,
                secondsSinceStart = current.secondsSinceStart,
                captivePortal = portal,
            ),
        )
        item {
            val color = when (mode) {
                Travel.PROTECTED -> Fine
                Travel.OFF -> Quiet
                Travel.PARTLY, Travel.CONNECTING -> Accent
                else -> Danger
            }
            Text(mode.title, style = MaterialTheme.typography.headlineMedium, color = color)
            Text(mode.means, color = Quiet)
        }
        item {
            when {
                current.wanted -> Button(onClick = { run("The VPN couldn't be stopped.") { vpn.down() } }) {
                    Text("Turn travel mode off")
                }
                current.coverage != null -> Button(
                    onClick = {
                        // Android asks once before an app may run a VPN.
                        val ask = VpnService.prepare(context)
                        if (ask == null) start() else consent.launch(ask)
                    },
                ) { Text("Turn travel mode on") }
            }
            problem?.let { Text(it, color = Danger) }
        }
        item {
            Block {
                Text("Stay covered if the VPN drops", style = MaterialTheme.typography.titleMedium)
                Text(
                    when {
                        current.alwaysOn == true && current.blocksWithoutVpn == true ->
                            "Android blocks everything that doesn't go through the VPN."
                        current.blocksWithoutVpn == false ->
                            "If the VPN stops, apps use the Wi-Fi directly. In VPN settings, choose " +
                                "Hüter Home, then switch on \"Always-on VPN\" and \"Block connections without VPN\"."
                        else ->
                            "Turn travel mode on to check. Android has the switch: \"Block connections without VPN\"."
                    },
                    color = Quiet,
                )
                TextButton(onClick = { Phone.start(context, Intent(Settings.ACTION_VPN_SETTINGS)) }) {
                    Text("Open VPN settings")
                }
            }
        }
        item {
            Block {
                Text(
                    if (current.coverage == null) "Add your VPN" else "Your VPN file is saved",
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    "Use the QR code Hüter on your PC shows for your home router, or a WireGuard " +
                        "file from any provider. It stays on this phone.",
                    color = Quiet,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(
                        onClick = {
                            scan.launch(
                                ScanOptions()
                                    .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                                    .setPrompt("Scan the VPN's QR code")
                                    .setBeepEnabled(false)
                                    .setOrientationLocked(false),
                            )
                        },
                    ) { Text("Scan QR code") }
                    OutlinedButton(
                        onClick = {
                            // A few devices have no file picker.
                            runCatching { pick.launch(arrayOf("*/*")) }
                                .onFailure { problem = "This phone has no way to pick a file. Scan the QR code." }
                        },
                    ) { Text("Open file") }
                }
                if (current.coverage != null) {
                    TextButton(onClick = { run("The file couldn't be removed.") { vpn.remove() } }) {
                        Text("Remove the VPN file")
                    }
                }
            }
        }
    }
}

/** A VPN file is a few hundred bytes. Anything much bigger is something else. */
private fun readSmall(context: Context, uri: Uri): String? = runCatching {
    context.contentResolver.openInputStream(uri)?.use { input ->
        val buffer = ByteArray(64 * 1024)
        var size = 0
        while (size < buffer.size) {
            val read = input.read(buffer, size, buffer.size - size)
            if (read < 0) break
            size += read
        }
        if (size < buffer.size) String(buffer, 0, size) else null
    }
}.getOrNull()

@Composable
private fun AppsTab(modifier: Modifier) {
    val context = LocalContext.current
    val apps = watch(every = 5000) { runCatching { installedApps(context) } }
    Page(modifier) {
        item {
            Text("What your apps can use", style = MaterialTheme.typography.titleLarge)
            Text("Apps you added. Android asks you before anything is removed.", color = Quiet)
        }
        if (apps == null) item { Text("Looking…") }
        if (apps?.isFailure == true) item { Text("Hüter couldn't read the list of apps.") }
        if (apps?.getOrNull()?.isEmpty() == true) item { Text("None of the apps you added can use these.") }
        items(apps?.getOrNull().orEmpty(), key = { it.packageName }) { app ->
            val uri = Uri.fromParts("package", app.packageName, null)
            Block {
                Text(app.name, style = MaterialTheme.typography.titleMedium)
                Text("Can use: ${app.may.joinToString()}", color = Quiet)
                Row {
                    TextButton(
                        onClick = {
                            Phone.start(context, Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, uri))
                        },
                    ) { Text("Permissions") }
                    TextButton(onClick = { Phone.start(context, Intent(Intent.ACTION_DELETE, uri)) }) {
                        Text("Uninstall")
                    }
                }
            }
        }
    }
}
