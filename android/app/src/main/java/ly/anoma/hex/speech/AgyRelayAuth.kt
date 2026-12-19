package ly.anoma.hex.speech

import org.json.JSONObject
import java.io.BufferedReader
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.net.HttpURLConnection
import java.net.URL

internal data class SoorGoogleAuthSession(
    val ok: Boolean,
    val account: String,
    val token: String,
    val email: String,
    val name: String?,
    val picture: String?,
    val desktopUrl: String,
    val mobileUrl: String,
)

internal data class SoorAuthConfig(
    val ok: Boolean,
    val googleEnabled: Boolean,
    val relayWssUrl: String,
)

/**
 * Zero-dependency HTTP client for exchanging a Google ID token for SOOR relay
 * credentials shared automatically across desktop and Android.
 */
internal class SoorGoogleAuthClient(
    private val baseHttpsUrl: String = AgyRelaySettings.DEFAULT_RELAY_HTTPS_URL,
) {
    fun fetchConfig(): Result<SoorAuthConfig> = runCatching {
        val url = URL("${baseHttpsUrl.trimEnd('/')}/v1/auth/config")
        val conn = (url.openConnection() as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 10_000
            readTimeout = 10_000
        }
        try {
            val code = conn.responseCode
            val body = readBody(conn, code in 200..299)
            if (code !in 200..299) {
                error("Could not load sign-in status ($code).")
            }
            val json = JSONObject(body)
            SoorAuthConfig(
                ok = json.optBoolean("ok", false),
                googleEnabled = json.optBoolean("googleEnabled", false),
                relayWssUrl = json.optString("relayWssUrl", AgyRelaySettings.DEFAULT_RELAY_WSS_URL),
            )
        } finally {
            conn.disconnect()
        }
    }

    fun exchangeGoogleIdToken(idToken: String): Result<SoorGoogleAuthSession> = runCatching {
        val url = URL("${baseHttpsUrl.trimEnd('/')}/v1/auth/google")
        val conn = (url.openConnection() as HttpURLConnection).apply {
            requestMethod = "POST"
            doOutput = true
            connectTimeout = 15_000
            readTimeout = 15_000
            setRequestProperty("Content-Type", "application/json")
        }
        try {
            OutputStreamWriter(conn.outputStream, Charsets.UTF_8).use { writer ->
                writer.write(JSONObject().put("idToken", idToken).toString())
            }
            val code = conn.responseCode
            val body = readBody(conn, code in 200..299)
            if (code !in 200..299) {
                val message = runCatching { JSONObject(body).optString("error") }.getOrNull()
                    ?.takeIf { it.isNotBlank() }
                    ?: when (code) {
                        401 -> "Google sign-in could not be verified. Please try again."
                        503 -> "Google sign-in is being finished. Please try again soon."
                        else -> "Sign-in failed. Please try again."
                    }
                error(message)
            }
            val json = JSONObject(body)
            SoorGoogleAuthSession(
                ok = json.optBoolean("ok", true),
                account = json.getString("account"),
                token = json.getString("token"),
                email = json.getString("email"),
                name = json.optString("name").takeIf { it.isNotBlank() && it != "null" },
                picture = json.optString("picture").takeIf { it.isNotBlank() && it != "null" },
                desktopUrl = json.optString("desktopUrl", ""),
                mobileUrl = json.optString("mobileUrl", ""),
            )
        } finally {
            conn.disconnect()
        }
    }

    private fun readBody(conn: HttpURLConnection, ok: Boolean): String {
        val stream = (if (ok) conn.inputStream else conn.errorStream) ?: return ""
        return BufferedReader(InputStreamReader(stream, Charsets.UTF_8)).use { it.readText() }
    }
}
