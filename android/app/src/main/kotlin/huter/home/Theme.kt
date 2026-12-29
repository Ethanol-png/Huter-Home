package huter.home

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

// The colours of web/design-system/tokens.json.
object Hu {
    val ink = Color(0xFF0B0B0C)
    val paper = Color(0xFFF4F0E6)
    val white = Color(0xFFFFFFFF)
    val yellow = Color(0xFFFFD400)
    val blue = Color(0xFF2F6BFF)
    val red = Color(0xFFD7261E)
    val chip = Color(0xFF2B2B30)
    val text2 = Color(0xFFC9C9CC)
    val text3 = Color(0xFF94949B)
    val inkText2 = Color(0xFF3A3A3C)
    val redText = Color(0xFFFF8A84)
}

@OptIn(ExperimentalTextApi::class)
private fun variable(id: Int, vararg weights: Int) = FontFamily(
    weights.map {
        Font(id, FontWeight(it), variationSettings = FontVariation.Settings(FontVariation.weight(it)))
    },
)

/** Saira for headings and numbers, Inter for text, both carried in the app. */
private val saira = variable(R.font.saira, 700, 900)
private val inter = variable(R.font.inter, 400, 600)

object Type {
    val giant = TextStyle(fontFamily = saira, fontWeight = FontWeight.Black, fontSize = 88.sp, lineHeight = 84.sp, letterSpacing = (-0.02).em)
    val headline = TextStyle(fontFamily = saira, fontWeight = FontWeight.Black, fontSize = 40.sp, lineHeight = 40.sp, letterSpacing = (-0.022).em)
    val title = TextStyle(fontFamily = saira, fontWeight = FontWeight.Black, fontSize = 22.sp, lineHeight = 25.sp, letterSpacing = (-0.01).em)
    val button = TextStyle(fontFamily = saira, fontWeight = FontWeight.Bold, fontSize = 17.sp, lineHeight = 20.sp)
    val label = TextStyle(fontFamily = saira, fontWeight = FontWeight.Bold, fontSize = 12.sp, lineHeight = 16.sp, letterSpacing = 0.14.em)
    val body = TextStyle(fontFamily = inter, fontWeight = FontWeight.Normal, fontSize = 16.sp, lineHeight = 24.sp)
    val link = TextStyle(fontFamily = inter, fontWeight = FontWeight.SemiBold, fontSize = 15.sp, textDecoration = TextDecoration.Underline)
}

@Composable
fun HuterTheme(content: @Composable () -> Unit) = MaterialTheme(
    colorScheme = darkColorScheme(
        primary = Hu.yellow,
        onPrimary = Hu.ink,
        background = Hu.ink,
        surface = Hu.ink,
        onBackground = Hu.white,
        onSurface = Hu.white,
    ),
    typography = Typography(bodyLarge = Type.body, bodyMedium = Type.body),
    content = content,
)

/** The website's button: square, solid, or an outline in the colour around it. */
@Composable
fun BlockButton(
    text: String,
    color: Color,
    onColor: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    outline: Boolean = false,
) = Box(
    modifier
        .defaultMinSize(minHeight = 54.dp)
        .then(if (outline) Modifier.border(2.dp, color) else Modifier.background(color))
        .clickable(role = Role.Button, onClick = onClick)
        .padding(horizontal = 24.dp, vertical = 14.dp),
    contentAlignment = Alignment.Center,
) { Text(text, style = Type.button, color = if (outline) color else onColor) }

/** An underlined link with a finger-sized target. */
@Composable
fun Link(text: String, color: Color, onClick: () -> Unit) = Box(
    Modifier.clickable(role = Role.Button, onClick = onClick).defaultMinSize(minHeight = 48.dp),
    contentAlignment = Alignment.CenterStart,
) { Text(text, style = Type.link, color = color) }

/** The yellow number tag: 01, 02, 03. */
@Composable
fun NumberTag(number: Int) = Box(
    Modifier.size(width = 36.dp, height = 28.dp).background(Hu.yellow),
    contentAlignment = Alignment.Center,
) { Text("%02d".format(number), style = Type.label.copy(letterSpacing = 0.em, fontSize = 14.sp), color = Hu.ink) }

@Composable
fun Rule(color: Color = Hu.chip, thickness: Int = 2) =
    Box(Modifier.fillMaxWidth().height(thickness.dp).background(color))

/**
 * The mark. [held] runs from 0, the circle outside, to 1, the circle inside the
 * guard's hands.
 */
@Composable
fun Mark(
    modifier: Modifier,
    guard: Color = Hu.yellow,
    home: Color = Hu.white,
    person: Color = Hu.blue,
    held: Float = 0f,
) = Canvas(modifier) {
    // Drawn on the mark's own 42 by 54 grid.
    val unit = minOf(size.width / 42f, size.height / 54f)
    scale(unit, unit, pivot = Offset.Zero) {
        drawRect(home, size = Size(12f, 12f))
        drawCircle(person, radius = 6f, center = Offset(36f - 15f * held, 6f + 26f * held))
        val u = Path().apply {
            moveTo(0f, 18f)
            lineTo(12f, 18f)
            lineTo(12f, 42f)
            lineTo(30f, 42f)
            lineTo(30f, 18f)
            lineTo(42f, 18f)
            lineTo(42f, 54f)
            lineTo(0f, 54f)
            close()
        }
        drawPath(u, guard)
    }
}

/** The bar at the top of every screen. */
@Composable
fun Brand(modifier: Modifier) = Row(
    modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 14.dp),
    verticalAlignment = Alignment.CenterVertically,
) {
    Mark(Modifier.size(width = 19.dp, height = 24.dp))
    Text("Hüter", style = Type.title, modifier = Modifier.padding(start = 10.dp))
    Text("HOME", style = Type.label, color = Hu.yellow, modifier = Modifier.padding(start = 8.dp))
}
