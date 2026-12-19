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
    Toggle("Desktop voice relay", "Send keyboard recordings to your paired desktop. Turn off to remove pairing.", enabled, noteLines = 4) {
        if (enabled) {
            settings.clearPairing()
            enabled = false
        } else showPairing(context, settings) { enabled = true }
    }
}

private fun showPairing(context: Context, settings: AgyRelaySettings, paired: () -> Unit) {
    val field = EditText(context).apply {
        hint = "Mobile pairing URL"
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        importantForAutofill = android.view.View.IMPORTANT_FOR_AUTOFILL_NO
    }
    val dialog = AlertDialog.Builder(context).setTitle("Pair desktop")
        .setMessage("Only use a mobile link from your own SOOR desktop. Recordings will go through the SOOR relay.")
        .setView(field).setNegativeButton(android.R.string.cancel, null).setPositiveButton("Pair", null).show()
    dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
        val uri = Uri.parse(field.text.toString().trim())
        val base = AgyRelaySettings.DEFAULT_RELAY_WSS_URL
        if (!uri.isHierarchical || uri.buildUpon().clearQuery().fragment(null).build().toString() != "$base/v1/relay" ||
            uri.getQueryParameter("role") != "mobile") {
            field.error = "Use the SOOR mobile pairing link"
            return@setOnClickListener
        }
        val account = uri.getQueryParameter("account").orEmpty()
        val token = uri.getQueryParameter("token").orEmpty()
        if (!account.matches(Regex("[a-zA-Z0-9_-]{8,64}")) || !token.matches(Regex("[a-f0-9]{64}"))) {
            field.error = "Invalid pairing credentials"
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
