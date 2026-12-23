package ly.anoma.hex

import android.app.AlertDialog
import android.content.Context
import android.net.Uri
import android.text.InputType
import android.widget.EditText
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import ly.anoma.hex.speech.AgyRelaySettings
import ly.anoma.hex.speech.DictationEngine

@Composable
internal fun RelayPairing() {
    val context = LocalContext.current
    val settings = remember(context) { AgyRelaySettings(context) }
    var enabled by remember { mutableStateOf(settings.isPaired() && settings.selectedEngine == DictationEngine.AgyCli) }
    var home by remember { mutableStateOf(settings.signatureHome) }
    var smart by remember { mutableStateOf(settings.smartEnabled) }
    Toggle("Gemini SMART", context.getString(R.string.soor_smart_note), smart, noteLines = 8) {
        if (it) {
            showSmartInvite(context) { code ->
                settings.smartInvite = code
                smart = true
            }
        } else {
            settings.smartInvite = null
            smart = false
        }
    }
    Rule()
    Toggle(context.getString(R.string.soor_relay),
        if (smart) context.getString(R.string.soor_paused) else context.getString(R.string.soor_relay_note),
        enabled && !smart, enabled = !smart, noteLines = 4) {
        if (enabled) {
            settings.clearPairing()
            home = false
            enabled = false
        } else showPairing(context, settings) { enabled = true }
    }
    if (enabled && !smart) {
        Rule()
        Toggle(context.getString(R.string.signature_home), context.getString(R.string.signature_note), home, noteLines = 5) {
            settings.signatureHome = it
            home = it
        }
    }
    Rule()
}

private fun showSmartInvite(context: Context, enable: (String) -> Unit) {
    val field = EditText(context).apply {
        hint = context.getString(R.string.soor_code)
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        importantForAutofill = android.view.View.IMPORTANT_FOR_AUTOFILL_NO
        isSaveEnabled = false
    }
    val dialog = AlertDialog.Builder(context)
        .setTitle(context.getString(R.string.soor_enable_title))
        .setMessage(context.getString(R.string.soor_explain))
        .setView(android.widget.FrameLayout(context).apply {
            val inset = (24 * resources.displayMetrics.density).toInt()
            setPadding(inset, 0, inset, 0)
            addView(field)
        })
        .setNegativeButton(android.R.string.cancel, null)
        .setPositiveButton(context.getString(R.string.soor_enable), null)
        .show()
    dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
        val code = field.text.toString().trim()
        if (!validSmartInvite(code)) {
            field.error = context.getString(R.string.soor_invalid)
        } else {
            enable(code)
            dialog.dismiss()
        }
    }
}

internal fun validSmartInvite(code: String): Boolean =
    code.length == 16 && code.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }

private fun showPairing(context: Context, settings: AgyRelaySettings, paired: () -> Unit) {
    val field = EditText(context).apply {
        hint = context.getString(R.string.soor_link)
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        importantForAutofill = android.view.View.IMPORTANT_FOR_AUTOFILL_NO
    }
    val dialog = AlertDialog.Builder(context).setTitle(context.getString(R.string.soor_pair_title))
        .setMessage(context.getString(R.string.soor_pair_note))
        .setView(field).setNegativeButton(android.R.string.cancel, null).setPositiveButton(context.getString(R.string.soor_pair), null).show()
    dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
        val uri = Uri.parse(field.text.toString().trim())
        val base = AgyRelaySettings.DEFAULT_RELAY_WSS_URL
        if (!uri.isHierarchical || uri.buildUpon().clearQuery().fragment(null).build().toString() != "$base/v1/relay" ||
            uri.getQueryParameter("role") != "mobile") {
            field.error = context.getString(R.string.soor_bad_link)
            return@setOnClickListener
        }
        val account = uri.getQueryParameter("account").orEmpty()
        val token = uri.getQueryParameter("token").orEmpty()
        if (!account.matches(Regex("[a-zA-Z0-9_-]{8,64}")) || !token.matches(Regex("[a-f0-9]{64}"))) {
            field.error = context.getString(R.string.soor_bad_pair)
            return@setOnClickListener
        }
        settings.relayBaseWssUrl = base
        settings.accountId = account
        settings.token = token
        settings.selectedEngine = DictationEngine.AgyCli
        paired()
        dialog.dismiss()
    }
}
