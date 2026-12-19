package ly.anoma.hex.speech

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val SoorObsidianInk = Color(0xFF090F1B)
private val SoorInk900 = Color(0xFF131720)
private val SoorInk800 = Color(0xFF20293A)
private val SoorInk700 = Color(0xFF2B364A)
private val SoorAngkorGold = Color(0xFFFFD175)
private val SoorBrass = Color(0xFFE5A93B)
private val SoorGoldHighlight = Color(0xFFFFF2C2)
private val SoorTextBase = Color(0xF0FFFFFF)
private val SoorTextMuted = Color(0x8FFFFFFF)
private val SoorSuccess = Color(0xFF34C759)
private val SoorDanger = Color(0xFFE54D42)

/**
 * Official SOOR sign-in screen styled with Obsidian Ink & Angkor Gold tokens.
 * Users tap "Continue with Google" to connect their phone and computer with
 * zero manual URLs or passcodes.
 */
@Composable
internal fun SoorLoginScreen(
    settings: AgyRelaySettings,
    onContinueWithGoogle: () -> Unit,
    onSignedOut: () -> Unit,
    onManualConnect: (url: String, account: String, token: String) -> Unit,
    modifier: Modifier = Modifier,
    isBusy: Boolean = false,
    statusMessage: String? = null,
    errorMessage: String? = null,
) {
    var showConnection by remember { mutableStateOf(false) }
    var serverUrl by remember { mutableStateOf(settings.relayBaseWssUrl) }
    var accountId by remember { mutableStateOf(settings.accountId) }
    var passcode by remember { mutableStateOf(settings.token) }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(SoorObsidianInk)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Spacer(Modifier.height(24.dp))

        SoorFiveTowerMark()

        Spacer(Modifier.height(20.dp))

        Text(
            text = "Sign in to SOOR",
            color = SoorGoldHighlight,
            fontSize = 24.sp,
            fontWeight = FontWeight.SemiBold,
        )

        Spacer(Modifier.height(8.dp))

        Text(
            text = "Use the same Google account on your phone and computer to sync voice typing automatically.",
            color = SoorTextMuted,
            fontSize = 14.sp,
            lineHeight = 20.sp,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(horizontal = 8.dp),
        )

        Spacer(Modifier.height(28.dp))

        if (settings.isSignedIn) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(SoorInk900)
                    .border(1.dp, SoorAngkorGold.copy(alpha = 0.25f), RoundedCornerShape(18.dp))
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(42.dp)
                            .clip(CircleShape)
                            .background(SoorInk800),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = settings.userEmail.take(1).uppercase(),
                            color = SoorAngkorGold,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 18.sp,
                        )
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = settings.userName.ifBlank { "Google Account" },
                            color = SoorTextBase,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Medium,
                        )
                        Text(
                            text = settings.userEmail,
                            color = SoorTextMuted,
                            fontSize = 13.sp,
                        )
                    }
                    Text(
                        text = "Ready",
                        color = SoorSuccess,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }

                Button(
                    onClick = onSignedOut,
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = SoorDanger.copy(alpha = 0.14f),
                        contentColor = SoorDanger,
                    ),
                ) {
                    Text("Sign out", fontWeight = FontWeight.Medium)
                }
            }
        } else {
            Button(
                onClick = onContinueWithGoogle,
                enabled = !isBusy,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp),
                shape = RoundedCornerShape(14.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = SoorAngkorGold,
                    contentColor = SoorObsidianInk,
                    disabledContainerColor = SoorAngkorGold.copy(alpha = 0.55f),
                    disabledContentColor = SoorObsidianInk,
                ),
            ) {
                if (isBusy) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(18.dp),
                        color = SoorObsidianInk,
                        strokeWidth = 2.dp,
                    )
                    Spacer(Modifier.width(10.dp))
                    Text("Signing in...", fontWeight = FontWeight.SemiBold)
                } else {
                    Text("Continue with Google", fontWeight = FontWeight.SemiBold, fontSize = 16.sp)
                }
            }
        }

        if (!statusMessage.isNullOrBlank()) {
            Spacer(Modifier.height(12.dp))
            Text(
                text = statusMessage,
                color = SoorAngkorGold,
                fontSize = 13.sp,
                textAlign = TextAlign.Center,
            )
        }

        if (!errorMessage.isNullOrBlank()) {
            Spacer(Modifier.height(12.dp))
            Text(
                text = errorMessage,
                color = SoorDanger,
                fontSize = 13.sp,
                textAlign = TextAlign.Center,
            )
        }

        Spacer(Modifier.height(24.dp))

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(18.dp))
                .background(SoorInk900)
                .border(1.dp, SoorInk700.copy(alpha = 0.6f), RoundedCornerShape(18.dp))
                .padding(14.dp),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { showConnection = !showConnection }
                    .padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Connection", color = SoorTextMuted, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                Text(if (showConnection) "Less" else "Show", color = SoorTextMuted, fontSize = 12.sp)
            }

            AnimatedVisibility(visible = showConnection) {
                Column(
                    modifier = Modifier.padding(top = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    OutlinedTextField(
                        value = serverUrl,
                        onValueChange = { serverUrl = it },
                        label = { Text("Server address") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = accountId,
                        onValueChange = { accountId = it },
                        label = { Text("Account") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = passcode,
                        onValueChange = { passcode = it },
                        label = { Text("Passcode") },
                        singleLine = true,
                        visualTransformation = PasswordVisualTransformation(),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Button(
                        onClick = { onManualConnect(serverUrl, accountId, passcode) },
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(10.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = SoorAngkorGold,
                            contentColor = SoorObsidianInk,
                        ),
                    ) {
                        Text("Connect", fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }
    }
}

@Composable
private fun SoorFiveTowerMark() {
    Row(
        modifier = Modifier
            .size(72.dp)
            .clip(RoundedCornerShape(20.dp))
            .background(SoorInk900)
            .border(1.dp, SoorAngkorGold.copy(alpha = 0.35f), RoundedCornerShape(20.dp)),
        horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(width = 4.dp, height = 14.dp).clip(RoundedCornerShape(2.dp)).background(SoorBrass))
        Box(Modifier.size(width = 4.dp, height = 24.dp).clip(RoundedCornerShape(2.dp)).background(SoorAngkorGold))
        Box(Modifier.size(width = 5.dp, height = 34.dp).clip(RoundedCornerShape(2.dp)).background(SoorGoldHighlight))
        Box(Modifier.size(width = 4.dp, height = 24.dp).clip(RoundedCornerShape(2.dp)).background(SoorAngkorGold))
        Box(Modifier.size(width = 4.dp, height = 14.dp).clip(RoundedCornerShape(2.dp)).background(SoorBrass))
    }
}
