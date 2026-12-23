package ly.anoma.hex

import android.content.Context
import android.content.res.Configuration
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.res.colorResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private enum class Appearance(val label: Int, val night: Int) {
    System(R.string.ui_appearance_system, Configuration.UI_MODE_NIGHT_UNDEFINED),
    Light(R.string.ui_appearance_light, Configuration.UI_MODE_NIGHT_NO),
    Dark(R.string.ui_appearance_dark, Configuration.UI_MODE_NIGHT_YES)
}

private val Context.appearancePreferences get() = getSharedPreferences("interface", Context.MODE_PRIVATE)
private fun Context.appearance(): Appearance {
    val name = appearancePreferences.getString("appearance", null)
    return Appearance.entries.firstOrNull { it.name == name } ?: Appearance.System
}

// Override only this Activity. System mode keeps tracking configuration changes.
// The keyboard still adapts to its host app's appearance.
internal fun Context.appearanceOverride(): Configuration? {
    val mode = appearance()
    return if (mode == Appearance.System) null else Configuration().apply { uiMode = mode.night }
}

@Composable
internal fun AppearancePicker() {
    val activity = LocalActivity.current ?: return
    var expanded by remember { mutableStateOf(false) }
    val current = remember(activity) { activity.appearance() }
    val gold = colorResource(R.color.gold_text)
    Box {
        TextButton(onClick = { expanded = true }, colors = ButtonDefaults.textButtonColors(contentColor = gold)) {
            Text(stringResource(current.label), fontSize = 15.sp, lineHeight = 24.sp, letterSpacing = 0.sp)
            Spacer(Modifier.width(6.dp))
            Canvas(Modifier.size(12.dp, 16.dp)) {
                val stroke = 1.7.dp.toPx()
                for (sign in listOf(-1f, 1f)) {
                    val point = Offset(center.x, center.y + 6.dp.toPx() * sign)
                    val edge = center.y + 2.dp.toPx() * sign
                    drawLine(gold, Offset(stroke, edge), point, stroke, StrokeCap.Round)
                    drawLine(gold, point, Offset(size.width - stroke, edge), stroke, StrokeCap.Round)
                }
            }
        }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false },
            containerColor = MaterialTheme.colorScheme.surfaceVariant) {
            Appearance.entries.forEach { mode ->
                DropdownMenuItem(
                    text = { Text(stringResource(mode.label), color = if (mode == current) gold else MaterialTheme.colorScheme.onSurface) },
                    modifier = Modifier.semantics { selected = mode == current },
                    onClick = {
                        expanded = false
                        if (mode != current) {
                            activity.appearancePreferences.edit().putString("appearance", mode.name).apply()
                            activity.recreate()
                        }
                    }
                )
            }
        }
    }
}
