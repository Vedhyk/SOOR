package ly.anoma.hex

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.res.colorResource
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import ly.anoma.hex.speech.SpeechPhase
import kotlin.math.sqrt

@Composable
internal fun HomeLink(icon: Int, title: Int, arrow: String = "›", action: (() -> Unit)? = null) {
    val tap = if (action == null) Modifier else Modifier.clickable(role = Role.Button, onClick = action)
    Row(Modifier.fillMaxWidth().then(tap).heightIn(min = 53.dp).padding(horizontal = 16.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Image(painterResource(icon), null, Modifier.size(20.dp),
            colorFilter = ColorFilter.tint(colorResource(R.color.quiet)))
        Spacer(Modifier.width(13.dp))
        Label(stringResource(title), weight = FontWeight.Medium, lines = 3, mod = Modifier.weight(1f).padding(vertical = 6.dp))
        if (action == null) AppearancePicker()
        else Label(arrow, muted = true, size = if (arrow == "›") 24 else 17, mod = Modifier.padding(start = 6.dp))
    }
}

@Composable
internal fun HomeDivider() {
    Spacer(Modifier.fillMaxWidth().padding(start = 49.dp).height(1.dp).background(colorResource(R.color.rule)))
}

@Composable
internal fun HomeVoiceBar(phase: SpeechPhase, level: () -> Float, dictate: () -> Unit, cancel: () -> Unit) {
    val gold = colorResource(R.color.angkor_gold)
    val ink = colorResource(R.color.launcher_background)
    val active = phase != SpeechPhase.Idle
    val history = remember(phase) { mutableStateListOf<Float>() }
    LaunchedEffect(phase) {
        while (phase == SpeechPhase.Listening) {
            history.add(sqrt(level().coerceIn(0f, 1f)).times(3f).coerceAtMost(1f))
            if (history.size > 110) history.removeAt(0)
            delay(75)
        }
    }
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(50)).background(colorResource(R.color.sheet))
        .border(1.dp, colorResource(R.color.rule), RoundedCornerShape(50)).padding(5.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Canvas(Modifier.weight(1f).height(40.dp).padding(horizontal = 9.dp)) {
            val step = 3.5.dp.toPx()
            val columns = (size.width / step).toInt()
            for (i in 0 until columns) {
                val amplitude = history.getOrNull(history.size - columns + i) ?: 0f
                val extent = (amplitude * 5).toInt()
                for (j in -5..5) {
                    val opacity = if (kotlin.math.abs(j) <= extent) 1f else 0.13f
                    drawCircle(gold.copy(alpha = opacity), 1.1.dp.toPx(), Offset((i+.5f)*step, center.y+j*step))
                }
            }
        }
        Row(Modifier.clip(RoundedCornerShape(50)).background(gold)
            .clickable(enabled = phase != SpeechPhase.Transcribing, role = Role.Button, onClick = dictate)
            .heightIn(min = 48.dp).padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Image(painterResource(if (active) R.drawable.ic_check else R.drawable.ic_mic), null,
                Modifier.size(19.dp), colorFilter = ColorFilter.tint(ink))
            Spacer(Modifier.width(5.dp))
            androidx.compose.material3.Text(stringResource(when (phase) {
                SpeechPhase.Idle -> R.string.home_dictate
                SpeechPhase.Transcribing -> R.string.soor_working
                else -> R.string.soor_finish
            }), color = ink, fontWeight = FontWeight.Medium)
        }
        if (active) Box(Modifier.size(48.dp).clickable(role = Role.Button, onClick = cancel),
            contentAlignment = Alignment.Center) {
            Image(painterResource(R.drawable.ic_cancel), stringResource(R.string.home_cancel),
                Modifier.size(19.dp), colorFilter = ColorFilter.tint(colorResource(R.color.ink)))
        }
    }
}

internal fun openSoorSite(context: android.content.Context) {
    val intent = android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse("https://soor-web.vercel.app/"))
    try { context.startActivity(intent) } catch (_: android.content.ActivityNotFoundException) {
        android.widget.Toast.makeText(context, intent.dataString, android.widget.Toast.LENGTH_LONG).show()
    }
}
