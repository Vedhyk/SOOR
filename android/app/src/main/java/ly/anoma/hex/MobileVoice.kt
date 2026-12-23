package ly.anoma.hex

import android.content.ActivityNotFoundException
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.horizontalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.colorResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import ly.anoma.hex.keyboard.hexClip

private const val mobilePackage = "com.google.android.apps.antigravity"
private const val antigravityWebUrl = "https://antigravity.google.com/remote"

/** Android's text selection and Share menus. Never follow a shared URI or submit a prompt. */
class MobileTextActivity : ComponentActivity() {
    override fun attachBaseContext(newBase: android.content.Context) {
        super.attachBaseContext(soOrInterfaceContext(newBase))
        newBase.appearanceOverride()?.let { applyOverrideConfiguration(it) }
    }

    override fun onCreate(savedInstanceState: android.os.Bundle?) {
        super.onCreate(savedInstanceState)
        val key = when (intent.action) {
            Intent.ACTION_PROCESS_TEXT -> Intent.EXTRA_PROCESS_TEXT
            Intent.ACTION_SEND -> Intent.EXTRA_TEXT
            else -> return finish()
        }
        val shared = runCatching { intent.getCharSequenceExtra(key)?.toString() }.getOrNull()
        if (intent.type != "text/plain" || shared.isNullOrBlank() || shared.length > 100_000) return finish()
        setContent { HexTheme { MobileVoiceEditor(shared) { finish() } } }
    }
}

internal fun mobilePunctuation(text: String) =
    text.replace(Regex("([ក-៓])[ \\t]+([។៕ៗ])"), "$1$2")

@Composable
internal fun MobileVoiceEntry() {
    var visible by remember { mutableStateOf(false) }
    HomeLink(R.drawable.soor_draft, R.string.mobile_voice) { visible = true }
    if (visible) MobileVoiceEditor { visible = false }
}

// The composer is external. Never read the clipboard on resume or persist a draft.
@Composable
private fun MobileVoiceEditor(initial: String = "", close: () -> Unit) {
    val context = LocalContext.current
    val clipboard = context.getSystemService(ClipboardManager::class.java)
    var draft by remember { mutableStateOf(initial) }
    var undo by remember { mutableStateOf<String?>(null) }
    var discard by remember { mutableStateOf(false) }
    var copied by remember { mutableStateOf(false) }
    fun change(text: String) {
        undo = draft
        draft = text
        copied = false
    }
    fun dismiss() { if (draft.isBlank()) close() else discard = true }
    fun launch(intent: Intent) {
        try { context.startActivity(intent) }
        catch (_: ActivityNotFoundException) {
            Toast.makeText(context, R.string.signature_missing, Toast.LENGTH_LONG).show()
        }
    }
    Dialog(onDismissRequest = ::dismiss, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.fillMaxSize(), color = colorResource(R.color.page)) {
            Column(Modifier.safeDrawingPadding().imePadding().padding(horizontal = 16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Label(stringResource(R.string.mobile_voice), size = 18, mod = Modifier.weight(1f), lines = 2)
                    Action(stringResource(R.string.mobile_exit), ::dismiss)
                }
                Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    Card {
                        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            Label(stringResource(R.string.mobile_intro), size = 18, lines = 3)
                            Label(stringResource(R.string.mobile_steps), size = 15, lines = Int.MAX_VALUE)
                            val installed = context.packageManager.getLaunchIntentForPackage(mobilePackage) != null
                            Button(onClick = {
                                launch(context.packageManager.getLaunchIntentForPackage(mobilePackage)
                                    ?: Intent(Intent.ACTION_VIEW, Uri.parse(antigravityWebUrl)))
                            }, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp), colors = ButtonDefaults.buttonColors(
                                containerColor = colorResource(R.color.angkor_gold), contentColor = colorResource(R.color.launcher_background))) {
                                Text(stringResource(if (installed) R.string.signature_mobile else R.string.mobile_install))
                            }
                        }
                    }
                    Card {
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            Action(stringResource(if (draft.isBlank()) R.string.mobile_paste else R.string.mobile_append)) {
                                val text = clipboard?.primaryClip?.let { if (it.itemCount > 0) it.getItemAt(0).text?.toString() else null }
                                if (text.isNullOrBlank()) Toast.makeText(context, R.string.mobile_empty, Toast.LENGTH_SHORT).show()
                                else change(if (draft.isBlank()) text else draft + "\n" + text)
                            }
                            if (undo != null) Action(stringResource(R.string.mobile_undo)) {
                                draft = undo.orEmpty(); undo = null; copied = false
                            }
                        }
                        OutlinedTextField(draft, { draft = it; copied = false; undo = null },
                            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = soorBody, lineHeight = 28.sp),
                            placeholder = { Text(stringResource(R.string.mobile_hint)) },
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp), minLines = 4, maxLines = 9)
                        if (draft.isNotEmpty()) {
                            if (mobilePunctuation(draft) != draft) Action(stringResource(R.string.mobile_clean)) {
                                change(mobilePunctuation(draft))
                            }
                            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) {
                                Action(stringResource(if (copied) R.string.home_copied else R.string.home_copy)) {
                                    clipboard?.setPrimaryClip(hexClip("SOOR", draft))
                                    copied = true
                                }
                                Action(stringResource(R.string.mobile_share)) {
                                    launch(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain")
                                        .putExtra(Intent.EXTRA_TEXT, draft), null))
                                }
                                Action(stringResource(R.string.home_clear)) { change("") }
                            }
                        } else Spacer(Modifier.height(14.dp))
                    }
                    Label(stringResource(R.string.mobile_privacy), muted = true, size = 14, lines = Int.MAX_VALUE)
                    Spacer(Modifier.height(12.dp))
                }
            }
        }
        if (discard) AlertDialog(onDismissRequest = { discard = false },
            title = { Text(stringResource(R.string.mobile_discard)) },
            confirmButton = { Action(stringResource(R.string.home_clear), close) },
            dismissButton = { Action(stringResource(R.string.mobile_keep)) { discard = false } })
    }
}
