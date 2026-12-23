package ly.anoma.hex

import android.app.LocaleManager
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import android.os.LocaleList
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Spacer
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.ButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.colorResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// Per-app resources only. Speech detection and the typing layout follow their own preferences.
private val Context.interfacePreferences get() = getSharedPreferences("interface", Context.MODE_PRIVATE)
private val Context.uiTag get() = interfacePreferences.getString("language", null) ?: "km-KH"

// Android 12 has no system per-app language API. Override only the two UI contexts.
internal fun soOrInterfaceContext(base: Context): Context {
    if (Build.VERSION.SDK_INT >= 33) return base
    return base.createConfigurationContext(Configuration().apply {
        setLocales(LocaleList.forLanguageTags(base.uiTag))
    })
}

internal fun Context.initializeInterfaceLanguage() {
    if (Build.VERSION.SDK_INT >= 33) {
        val manager = getSystemService(LocaleManager::class.java) ?: return
        if (manager.applicationLocales.isEmpty) manager.applicationLocales = LocaleList.forLanguageTags(uiTag)
    }
}

@Composable
internal fun InterfaceLanguageToggle() {
    val activity = LocalActivity.current ?: return
    val khmer = LocalConfiguration.current.locales[0].language == "km"
    val gold = colorResource(R.color.gold_text)
    val label = if (khmer) "ប្ដូរទៅភាសាអង់គ្លេស" else "Switch to Khmer"
    TextButton(
        onClick = {
            val tag = if (khmer) "en-US" else "km-KH"
            activity.interfacePreferences.edit().putString("language", tag).apply()
            if (Build.VERSION.SDK_INT >= 33) {
                activity.getSystemService(LocaleManager::class.java)?.applicationLocales = LocaleList.forLanguageTags(tag)
            } else activity.recreate()
        },
        colors = ButtonDefaults.textButtonColors(contentColor = gold),
        modifier = Modifier.semantics { contentDescription = label }
    ) {
        Canvas(Modifier.size(15.dp)) {
            val stroke = Stroke(1.2.dp.toPx())
            val r = size.width / 2 - stroke.width / 2
            drawCircle(gold, radius = r, style = stroke)
            drawOval(gold, Offset(center.x - r * .45f, center.y - r), Size(.9f * r, 2 * r), style = stroke)
            drawLine(gold, Offset(center.x - r, center.y), Offset(center.x + r, center.y), stroke.width)
        }
        Spacer(Modifier.width(5.dp))
        Text(if (khmer) "EN" else "ខ្មែរ", fontWeight = FontWeight.SemiBold,
            fontSize = 14.sp, lineHeight = 24.sp, letterSpacing = 0.sp)
    }
}
