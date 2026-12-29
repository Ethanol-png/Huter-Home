package huter.home

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.net.VpnService
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import huter.core.Overview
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

private data class Tab(val label: String, val icon: Int)

private val tabs = listOf(
    Tab("Check", R.drawable.hu_shield_ok_line),
    Tab("Travel", R.drawable.hu_lock_line),
    Tab("Apps", R.drawable.hu_privacy_line),
)

@Composable
fun HuterScreen(vpn: TravelVpn) = HuterTheme {
    var tab by rememberSaveable { mutableIntStateOf(0) }
    Scaffold(
        containerColor = Hu.ink,
        topBar = { Brand(Modifier.statusBarsPadding()) },
        bottomBar = { TabBar(tab) { tab = it } },
    ) { padding ->
        val modifier = Modifier.fillMaxSize().padding(padding)
        when (tab) {
            0 -> CheckTab(modifier)
            1 -> TravelTab(vpn, modifier)
            else -> AppsTab(modifier)
        }
    }
}

@Composable
private fun TabBar(selected: Int, select: (Int) -> Unit) = Column(Modifier.background(Hu.ink)) {
    Rule()
    Row(Modifier.navigationBarsPadding()) {
        tabs.forEachIndexed { index, tab ->
            val on = index == selected
            val color = if (on) Hu.white else Hu.text3
            Column(
                Modifier.weight(1f).selectable(selected = on, role = Role.Tab) { select(index) },
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Box(Modifier.fillMaxWidth().height(4.dp).background(if (on) Hu.yellow else Color.Transparent))
                Image(
                    painterResource(tab.icon),
                    contentDescription = null,
                    modifier = Modifier.padding(top = 10.dp).size(24.dp),
                    colorFilter = ColorFilter.tint(if (on) Hu.yellow else color),
                )
                Text(
                    tab.label.uppercase(),
                    style = Type.label,
                    color = color,
                    modifier = Modifier.padding(top = 4.dp, bottom = 10.dp),
                )
            }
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
private fun CheckTab(modifier: Modifier) {
    val context = LocalContext.current
    val result = watch { overview(check(Phone.facts(context), LocalDate.now())) }
    LazyColumn(modifier) {
        item { ScoreHero(result) }
        itemsIndexed(result?.findings.orEmpty(), key = { _, finding -> finding.id }) { index, finding ->
            Column(Modifier.padding(horizontal = 20.dp)) {
                Row(Modifier.padding(top = 20.dp), verticalAlignment = Alignment.Top) {
                    NumberTag(index + 1)
                    Text(finding.title, style = Type.title, modifier = Modifier.weight(1f).padding(horizontal = 16.dp))
                    StatusShape(finding.status)
                }
                Column(Modifier.padding(start = 52.dp, top = 8.dp, bottom = 12.dp)) {
                    Text(finding.means, color = Hu.text2)
                    finding.page?.let { page ->
                        Link("Open settings", Hu.yellow) { Phone.open(context, page) }
                    }
                }
                Rule()
            }
        }
    }
}

/** The score, big, on a block of the colour that says how things stand. */
@Composable
private fun ScoreHero(result: Overview?) {
    val urgent = result?.findings?.any { it.status == Status.URGENT } == true
    val block by animateColorAsState(if (urgent) Hu.red else Hu.yellow, tween(280), label = "block")
    val on = if (urgent) Hu.white else Hu.ink
    val score = result?.score
    val drawn by animateFloatAsState((score ?: 0) / 100f, tween(700), label = "score")

    Column(Modifier.fillMaxWidth().background(block).padding(20.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(168.dp), contentAlignment = Alignment.Center) {
                Canvas(Modifier.fillMaxSize().padding(7.dp)) {
                    val stroke = Stroke(14.dp.toPx(), cap = StrokeCap.Round)
                    drawArc(on.copy(alpha = 0.18f), 0f, 360f, false, style = stroke)
                    if (drawn > 0f) drawArc(on, -90f, 360f * drawn, false, style = stroke)
                }
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(score?.toString() ?: "–", style = Type.giant.copy(fontSize = 60.sp, lineHeight = 60.sp), color = on)
                    Text("SAFETY SCORE", style = Type.label.copy(fontSize = 10.sp), color = on, modifier = Modifier.offset(y = (-6).dp))
                }
            }
            Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
                Mark(
                    Modifier.size(width = 84.dp, height = 108.dp),
                    guard = on,
                    home = on,
                    person = if (urgent) Hu.ink else Hu.blue,
                )
            }
        }
        Text(
            result?.verdict ?: "Looking at your phone",
            style = Type.headline,
            color = on,
            modifier = Modifier.padding(top = 20.dp),
        )
    }
}

/** Every status has its own shape, so none depends on colour alone. */
@Composable
private fun StatusShape(status: Status) {
    val (icon, color, name) = when (status) {
        Status.GOOD -> Triple(R.drawable.hu_alert_ok_solid, Hu.blue, "Good")
        Status.ATTENTION -> Triple(R.drawable.hu_alert_notice_solid, Hu.yellow, "Needs attention")
        Status.URGENT -> Triple(R.drawable.hu_alert_urgent_solid, Hu.red, "Urgent")
        Status.UNKNOWN -> Triple(R.drawable.hu_help_line, Hu.text3, "Couldn't check")
    }
    Image(painterResource(icon), name, Modifier.size(26.dp), colorFilter = ColorFilter.tint(color))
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

    val (current, portal) = state ?: return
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
    val turnOn = {
        // Android asks once before an app may run a VPN.
        val ask = VpnService.prepare(context)
        if (ask == null) start() else consent.launch(ask)
    }

    LazyColumn(modifier) {
        item {
            TravelHero(mode, problem) { on ->
                when {
                    current.wanted ->
                        BlockButton("Turn travel mode off", on, if (on == Hu.ink) Hu.white else Hu.ink, { run("The VPN couldn't be stopped.") { vpn.down() } })
                    current.coverage != null ->
                        BlockButton("Turn travel mode on", on, Hu.yellow, { turnOn() })
                }
            }
        }
        item {
            Column(Modifier.padding(horizontal = 20.dp)) {
                Section(1, if (current.coverage == null) "Add your VPN" else "Your VPN file is saved") {
                    Text(
                        "Use the QR code Hüter on your PC shows for your home router, or a WireGuard " +
                            "file from any provider. It stays on this phone.",
                        color = Hu.text2,
                    )
                    Row(Modifier.padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        BlockButton("Scan QR code", Hu.yellow, Hu.ink, {
                            scan.launch(
                                ScanOptions()
                                    .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                                    .setPrompt("Scan the VPN's QR code")
                                    .setBeepEnabled(false)
                                    .setOrientationLocked(false),
                            )
                        })
                        BlockButton("Open file", Hu.white, Hu.ink, {
                            // A few devices have no file picker.
                            runCatching { pick.launch(arrayOf("*/*")) }
                                .onFailure { problem = "This phone has no way to pick a file. Scan the QR code." }
                        }, outline = true)
                    }
                    if (current.coverage != null) {
                        Link("Remove the VPN file", Hu.yellow) { run("The file couldn't be removed.") { vpn.remove() } }
                    }
                }
                Section(2, "Stay covered if the VPN drops") {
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
                        color = Hu.text2,
                    )
                    Link("Open VPN settings", Hu.yellow) {
                        Phone.start(context, Intent(Settings.ACTION_VPN_SETTINGS))
                    }
                }
            }
        }
    }
}

/**
 * The state of travel mode, told by the mark as well as the words: the circle is
 * you, and it sits inside the guard's hands only when you are protected.
 */
@Composable
private fun TravelHero(mode: Travel, problem: String?, button: @Composable (on: Color) -> Unit) {
    val (color, on) = when (mode) {
        Travel.PROTECTED -> Hu.blue to Hu.ink
        Travel.OFF -> Hu.paper to Hu.ink
        Travel.PARTLY, Travel.CONNECTING -> Hu.yellow to Hu.ink
        else -> Hu.red to Hu.white
    }
    val block by animateColorAsState(color, tween(280), label = "block")
    val held by animateFloatAsState(if (mode == Travel.PROTECTED) 1f else 0f, tween(600), label = "held")
    val protected = mode == Travel.PROTECTED

    Column(Modifier.fillMaxWidth().background(block).padding(20.dp)) {
        Box(Modifier.fillMaxWidth().padding(vertical = 8.dp), contentAlignment = Alignment.Center) {
            Mark(
                Modifier.size(width = 112.dp, height = 144.dp),
                guard = if (protected) Hu.yellow else on,
                home = on,
                person = if (protected) Hu.white else if (mode == Travel.OFF) Hu.blue else on,
                held = held,
            )
        }
        Text(mode.title, style = Type.headline, color = on, modifier = Modifier.padding(top = 16.dp))
        Text(mode.means, color = on, modifier = Modifier.padding(top = 10.dp, bottom = 18.dp))
        // The button takes the block's text colour, so it stands out on every block.
        button(on)
        problem?.let { Text(it, color = on, style = Type.button, modifier = Modifier.padding(top = 12.dp)) }
    }
}

@Composable
private fun Section(number: Int, title: String, content: @Composable () -> Unit) {
    Row(Modifier.padding(top = 24.dp), verticalAlignment = Alignment.CenterVertically) {
        NumberTag(number)
        Text(title, style = Type.title, modifier = Modifier.padding(start = 16.dp))
    }
    Column(Modifier.padding(start = 52.dp, top = 10.dp, bottom = 16.dp)) { content() }
    Rule()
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

/** On paper, with the website's heavy rules between the apps. */
@Composable
private fun AppsTab(modifier: Modifier) {
    val context = LocalContext.current
    val apps = watch(every = 5000) { runCatching { installedApps(context) } }
    LazyColumn(modifier.background(Hu.paper)) {
        item {
            Column(Modifier.padding(start = 20.dp, end = 20.dp, top = 28.dp, bottom = 20.dp)) {
                Text("What your apps can use", style = Type.headline, color = Hu.ink)
                Text(
                    "Apps you added. Android asks you before anything is removed.",
                    color = Hu.inkText2,
                    modifier = Modifier.padding(top = 12.dp),
                )
            }
        }
        val message = when {
            apps == null -> "Looking…"
            apps.isFailure -> "Hüter couldn't read the list of apps."
            apps.getOrThrow().isEmpty() -> "None of the apps you added can use these."
            else -> null
        }
        message?.let { item { Text(it, color = Hu.ink, modifier = Modifier.padding(horizontal = 20.dp)) } }
        items(apps?.getOrNull().orEmpty(), key = { it.packageName }) { app ->
            val uri = Uri.fromParts("package", app.packageName, null)
            Column(Modifier.padding(horizontal = 20.dp)) {
                Rule(Hu.ink, 5)
                Text(app.name, style = Type.title, color = Hu.ink, modifier = Modifier.padding(top = 14.dp))
                Text(
                    "Can use: ${app.may.joinToString()}",
                    color = Hu.inkText2,
                    modifier = Modifier.padding(top = 4.dp),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                    Link("Permissions", Hu.ink) {
                        Phone.start(context, Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, uri))
                    }
                    Link("Uninstall", Hu.ink) { Phone.start(context, Intent(Intent.ACTION_DELETE, uri)) }
                }
            }
        }
    }
}
