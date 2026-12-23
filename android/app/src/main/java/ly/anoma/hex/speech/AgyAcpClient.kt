package ly.anoma.hex.speech

import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Zero-dependency Kotlin client for SOOR's standalone `agy acp` bridge
 * (`POST /v1/rpc` and `GET /health`). Matches `AgyTranscribeClient`'s
 * pure-JDK convention (no OkHttp / external deps).
 */
internal sealed interface AgyAcpOutcome {
    data class Success(val result: JSONObject) : AgyAcpOutcome
    data object Unauthorized : AgyAcpOutcome
    data object EmptyReply : AgyAcpOutcome
    data class Failure(val code: Int, val message: String) : AgyAcpOutcome
}

internal object AgyAcpClient {
    private const val CONNECT_TIMEOUT_MS = 10_000
    private const val READ_TIMEOUT_MS = 60_000

    fun healthCheck(baseHttpsUrl: String): Boolean {
        val normalized = baseHttpsUrl.trimEnd('/')
        val conn = (URL("$normalized/health").openConnection() as? HttpURLConnection) ?: return false
        return try {
            conn.requestMethod = "GET"
            conn.connectTimeout = CONNECT_TIMEOUT_MS
            conn.readTimeout = CONNECT_TIMEOUT_MS
            if (conn.responseCode != 200) return false
            val body = conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
            JSONObject(body).optBoolean("ok", false)
        } catch (_: Exception) {
            false
        } finally {
            conn.disconnect()
        }
    }

    fun initialize(
        baseHttpsUrl: String,
        token: String,
        requestId: Int = 1
    ): AgyAcpOutcome {
        val params = JSONObject()
            .put("protocolVersion", 1)
            .put("clientCapabilities", JSONObject())
            .put(
                "clientInfo",
                JSONObject()
                    .put("name", "soor-android")
                    .put("version", "1.0.0")
            )
        return rpc(baseHttpsUrl, token, requestId, "initialize", params)
    }

    fun createSession(
        baseHttpsUrl: String,
        token: String,
        cwd: String,
        requestId: Int = 2
    ): AgyAcpOutcome {
        val params = JSONObject()
            .put("cwd", cwd)
            .put("mcpServers", JSONArray())
        return rpc(baseHttpsUrl, token, requestId, "session/new", params)
    }

    fun rpc(
        baseHttpsUrl: String,
        token: String,
        requestId: Int,
        method: String,
        params: JSONObject = JSONObject()
    ): AgyAcpOutcome {
        val normalized = baseHttpsUrl.trimEnd('/')
        val conn = (URL("$normalized/v1/rpc").openConnection() as? HttpURLConnection)
            ?: return AgyAcpOutcome.Failure(500, "Failed to open HTTP connection")
        return try {
            conn.requestMethod = "POST"
            conn.doOutput = true
            conn.connectTimeout = CONNECT_TIMEOUT_MS
            conn.readTimeout = READ_TIMEOUT_MS
            conn.setRequestProperty("Content-Type", "application/json")
            conn.setRequestProperty("Authorization", "Bearer $token")

            val payload = JSONObject()
                .put("jsonrpc", "2.0")
                .put("id", requestId)
                .put("method", method)
                .put("params", params)

            conn.outputStream.bufferedWriter(Charsets.UTF_8).use { it.write(payload.toString()) }
            val status = conn.responseCode
            if (status == 401) return AgyAcpOutcome.Unauthorized

            val stream = if (status in 200..299) conn.inputStream else conn.errorStream
            val body = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()
            if (body.isBlank()) return AgyAcpOutcome.EmptyReply

            val json = JSONObject(body)
            val err = json.optJSONObject("error")
            if (err != null) {
                return AgyAcpOutcome.Failure(
                    err.optInt("code", status),
                    err.optString("message", "ACP error")
                )
            }
            val result = json.optJSONObject("result")
                ?: return AgyAcpOutcome.Failure(status, json.optString("error", "Missing ACP result"))
            AgyAcpOutcome.Success(result)
        } catch (e: Exception) {
            AgyAcpOutcome.Failure(-1, e.message ?: "ACP network failure")
        } finally {
            conn.disconnect()
        }
    }
}
