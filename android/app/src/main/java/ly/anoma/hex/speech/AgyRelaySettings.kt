package ly.anoma.hex.speech

import android.content.Context

/**
 * Lightweight persistence for the paired Cloudflare Worker AGY relay settings.
 * Uses a dedicated `SharedPreferences` file (`soor_agy_relay`) with zero extra dependencies.
 */
internal class AgyRelaySettings(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    var relayBaseWssUrl: String
        get() = prefs.getString(KEY_RELAY_BASE_WSS_URL, "").orEmpty().trim()
        set(value) {
            prefs.edit().putString(KEY_RELAY_BASE_WSS_URL, value.trim()).apply()
        }

    var accountId: String
        get() = prefs.getString(KEY_ACCOUNT_ID, "").orEmpty().trim()
        set(value) {
            prefs.edit().putString(KEY_ACCOUNT_ID, value.trim()).apply()
        }

    var token: String
        get() = prefs.getString(KEY_TOKEN, "").orEmpty().trim()
        set(value) {
            prefs.edit().putString(KEY_TOKEN, value.trim()).apply()
        }

    var selectedEngine: DictationEngine
        get() = DictationEngine.fromId(prefs.getString(KEY_SELECTED_ENGINE, DictationEngine.DEFAULT.id))
        set(value) {
            prefs.edit().putString(KEY_SELECTED_ENGINE, value.id).apply()
        }

    fun isPaired(): Boolean {
        val url = relayBaseWssUrl
        return url.startsWith("wss://", ignoreCase = true) &&
            url.length > WSS_SCHEME.length &&
            accountId.isNotBlank() &&
            token.isNotBlank()
    }

    fun relayUrl(): String? =
        if (isPaired()) buildAgyRelayUrl(relayBaseWssUrl, accountId, token) else null

    fun clearPairing() {
        prefs.edit()
            .remove(KEY_RELAY_BASE_WSS_URL)
            .remove(KEY_ACCOUNT_ID)
            .remove(KEY_TOKEN)
            .apply()
    }

    companion object {
        const val PREFS_NAME = "soor_agy_relay"
        private const val WSS_SCHEME = "wss://"
        private const val KEY_RELAY_BASE_WSS_URL = "relay_base_wss_url"
        private const val KEY_ACCOUNT_ID = "account_id"
        private const val KEY_TOKEN = "token"
        private const val KEY_SELECTED_ENGINE = "selected_engine"
    }
}
