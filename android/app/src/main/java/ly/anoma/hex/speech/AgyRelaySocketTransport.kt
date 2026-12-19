package ly.anoma.hex.speech

import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.EOFException
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.net.URI
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64
import java.util.concurrent.atomic.AtomicBoolean
import javax.net.ssl.SSLSocket
import javax.net.ssl.SSLSocketFactory

/**
 * Pure-JDK RFC 6455 WebSocket implementation of [AgyRelayTransport].
 * Zero external Gradle dependencies; supports `wss://` (443) and `ws://` (80) for local tests.
 */
internal class AgyRelaySocketTransport(
    private val connectTimeoutMs: Int = 10_000,
) : AgyRelayTransport {
    private val writeLock = Any()
    private val random = SecureRandom()

    @Volatile
    private var activeSession: Session? = null

    override fun connect(url: String, onEvent: (AgyRelayEvent) -> Unit) {
        close()
        val session = Session(url, onEvent)
        activeSession = session
        Thread({ runSession(session) }, "soor-agy-relay-ws").apply {
            isDaemon = true
            start()
        }
    }

    override fun sendText(json: String) {
        val session = activeSession ?: return
        if (session.closed.get()) return
        runCatching {
            writeFrame(session, OPCODE_TEXT, json.toByteArray(Charsets.UTF_8))
        }.onFailure {
            closeSession(session, sendCloseFrame = false)
        }
    }

    override fun sendBinary(pcmS16Le: ByteArray) {
        val session = activeSession ?: return
        if (session.closed.get() || pcmS16Le.isEmpty()) return
        runCatching {
            writeFrame(session, OPCODE_BINARY, pcmS16Le)
        }.onFailure {
            closeSession(session, sendCloseFrame = false)
        }
    }

    override fun close() {
        val session = activeSession ?: return
        activeSession = null
        closeSession(session, sendCloseFrame = true)
    }

    private fun runSession(session: Session) {
        var socket: Socket? = null
        try {
            val uri = URI(session.url)
            val scheme = uri.scheme?.lowercase()
                ?: throw IllegalArgumentException("Missing WebSocket scheme")
            val useTls = when (scheme) {
                "wss" -> true
                "ws" -> false
                else -> throw IllegalArgumentException("Unsupported WebSocket scheme: $scheme")
            }
            val host = uri.host ?: throw IllegalArgumentException("Missing WebSocket host")
            val defaultPort = if (useTls) 443 else 80
            val port = if (uri.port > 0) uri.port else defaultPort

            val rawSocket = Socket()
            rawSocket.connect(InetSocketAddress(host, port), connectTimeoutMs)
            rawSocket.tcpNoDelay = true

            socket = if (useTls) {
                val factory = SSLSocketFactory.getDefault() as SSLSocketFactory
                (factory.createSocket(rawSocket, host, port, true) as SSLSocket).apply {
                    sslParameters = sslParameters.apply {
                        endpointIdentificationAlgorithm = "HTTPS"
                    }
                    startHandshake()
                }
            } else {
                rawSocket
            }

            if (session.closed.get()) return
            session.socket = socket

            val input = DataInputStream(BufferedInputStream(socket.getInputStream()))
            val output = socket.getOutputStream()
            session.output = output

            performHandshake(uri, host, port, useTls, input, output)
            readLoop(session, input)
        } catch (err: Exception) {
            if (!session.closed.get()) {
                session.onEvent(
                    AgyRelayEvent.Error(
                        code = "connection_failed",
                        message = err.message ?: err.javaClass.simpleName
                    )
                )
            }
        } finally {
            session.closed.set(true)
            runCatching { socket?.close() }
            if (activeSession === session) {
                activeSession = null
            }
            if (session.disconnectedEmitted.compareAndSet(false, true)) {
                session.onEvent(AgyRelayEvent.Disconnected)
            }
        }
    }

    private fun performHandshake(
        uri: URI,
        host: String,
        port: Int,
        useTls: Boolean,
        input: DataInputStream,
        output: OutputStream,
    ) {
        val keyBytes = ByteArray(16)
        random.nextBytes(keyBytes)
        val secKey = Base64.getEncoder().encodeToString(keyBytes)
        val expectedAccept = computeAcceptKey(secKey)

        val rawPath = uri.rawPath?.takeIf { it.isNotEmpty() } ?: "/"
        val target = if (uri.rawQuery.isNullOrEmpty()) rawPath else "$rawPath?${uri.rawQuery}"
        val formattedHost = if (':' in host && !host.startsWith('[')) "[$host]" else host
        val defaultPort = if (useTls) 443 else 80
        val hostHeader = if (port == defaultPort) formattedHost else "$formattedHost:$port"

        val request = buildString {
            append("GET ").append(target).append(" HTTP/1.1\r\n")
            append("Host: ").append(hostHeader).append("\r\n")
            append("Upgrade: websocket\r\n")
            append("Connection: Upgrade\r\n")
            append("Sec-WebSocket-Key: ").append(secKey).append("\r\n")
            append("Sec-WebSocket-Version: 13\r\n")
            append("\r\n")
        }

        output.write(request.toByteArray(Charsets.US_ASCII))
        output.flush()

        val statusLine = readHttpLine(input)
            ?: throw EOFException("Unexpected EOF during WebSocket handshake")
        val statusParts = statusLine.split(' ')
        val statusCode = statusParts.getOrNull(1)?.toIntOrNull()
        if (statusCode != 101) {
            throw IllegalStateException("WebSocket handshake rejected: $statusLine")
        }

        var acceptHeader: String? = null
        var headerCount = 0
        while (true) {
            val line = readHttpLine(input)
                ?: throw EOFException("Unexpected EOF reading WebSocket headers")
            if (line.isEmpty()) break
            if (++headerCount > MAX_HTTP_HEADERS) {
                throw IllegalStateException("Too many WebSocket handshake headers")
            }
            val colon = line.indexOf(':')
            if (colon > 0) {
                val name = line.substring(0, colon).trim()
                if (name.equals("Sec-WebSocket-Accept", ignoreCase = true)) {
                    acceptHeader = line.substring(colon + 1).trim()
                }
            }
        }

        if (acceptHeader != expectedAccept) {
            throw IllegalStateException("Invalid Sec-WebSocket-Accept header")
        }
    }

    private fun readHttpLine(input: DataInputStream): String? {
        val buffer = ByteArrayOutputStream(128)
        while (true) {
            val byte = input.read()
            if (byte == -1) {
                return if (buffer.size() == 0) null else buffer.toString(Charsets.US_ASCII.name())
            }
            if (byte == '\n'.code) {
                val bytes = buffer.toByteArray()
                val len = if (bytes.isNotEmpty() && bytes[bytes.size - 1] == '\r'.code.toByte()) {
                    bytes.size - 1
                } else {
                    bytes.size
                }
                return String(bytes, 0, len, Charsets.US_ASCII)
            }
            if (buffer.size() >= MAX_HTTP_LINE_BYTES) {
                throw IllegalStateException("WebSocket handshake header line too long")
            }
            buffer.write(byte)
        }
    }

    private fun readLoop(session: Session, input: DataInputStream) {
        var messageOpcode = -1
        var messageBuffer: ByteArrayOutputStream? = null

        while (!session.closed.get()) {
            val b0 = input.read()
            if (b0 == -1) break
            val b1 = input.read()
            if (b1 == -1) break

            val fin = (b0 and 0x80) != 0
            val opcode = b0 and 0x0F
            val masked = (b1 and 0x80) != 0
            var payloadLen = (b1 and 0x7F).toLong()

            if (payloadLen == 126L) {
                payloadLen = input.readUnsignedShort().toLong()
            } else if (payloadLen == 127L) {
                payloadLen = input.readLong()
            }
            if (payloadLen < 0 || payloadLen > MAX_INCOMING_FRAME_BYTES) {
                throw IllegalStateException("WebSocket frame too large: $payloadLen")
            }

            val maskKey = if (masked) {
                ByteArray(4).also { input.readFully(it) }
            } else {
                null
            }

            val payload = ByteArray(payloadLen.toInt())
            if (payload.isNotEmpty()) {
                input.readFully(payload)
                if (maskKey != null) {
                    for (i in payload.indices) {
                        payload[i] = (payload[i].toInt() xor maskKey[i and 3].toInt()).toByte()
                    }
                }
            }

            when (opcode) {
                OPCODE_PING -> {
                    runCatching { writeFrame(session, OPCODE_PONG, payload) }
                }
                OPCODE_PONG -> Unit
                OPCODE_CLOSE -> {
                    if (!session.closed.get()) {
                        runCatching { writeFrame(session, OPCODE_CLOSE, ByteArray(0)) }
                    }
                    break
                }
                OPCODE_TEXT, OPCODE_BINARY -> {
                    if (fin) {
                        if (opcode == OPCODE_TEXT) {
                            deliverText(session, payload)
                        }
                        messageOpcode = -1
                        messageBuffer = null
                    } else {
                        messageOpcode = opcode
                        messageBuffer = ByteArrayOutputStream(payload.size).apply {
                            write(payload)
                        }
                    }
                }
                OPCODE_CONTINUATION -> {
                    val buf = messageBuffer ?: continue
                    buf.write(payload)
                    if (fin) {
                        if (messageOpcode == OPCODE_TEXT) {
                            deliverText(session, buf.toByteArray())
                        }
                        messageOpcode = -1
                        messageBuffer = null
                    }
                }
            }
        }
    }

    private fun deliverText(session: Session, payload: ByteArray) {
        val text = String(payload, Charsets.UTF_8)
        AgyRelayCodec.decodeEvent(text)?.let(session.onEvent)
    }

    private fun writeFrame(session: Session, opcode: Int, payload: ByteArray) {
        val maskKey = ByteArray(4)
        random.nextBytes(maskKey)
        val header = ByteArrayOutputStream(14)
        header.write(0x80 or (opcode and 0x0F))
        val len = payload.size
        when {
            len <= 125 -> header.write(0x80 or len)
            len <= 0xFFFF -> {
                header.write(0x80 or 126)
                header.write((len ushr 8) and 0xFF)
                header.write(len and 0xFF)
            }
            else -> {
                header.write(0x80 or 127)
                val lenLong = len.toLong()
                for (shift in 56 downTo 0 step 8) {
                    header.write(((lenLong ushr shift) and 0xFFL).toInt())
                }
            }
        }
        header.write(maskKey)

        val frame = ByteArray(header.size() + len)
        val headerBytes = header.toByteArray()
        System.arraycopy(headerBytes, 0, frame, 0, headerBytes.size)
        for (i in 0 until len) {
            frame[headerBytes.size + i] = (payload[i].toInt() xor maskKey[i and 3].toInt()).toByte()
        }

        synchronized(writeLock) {
            val out = session.output ?: return
            if (session.closed.get() && opcode != OPCODE_CLOSE) return
            out.write(frame)
            out.flush()
        }
    }

    private fun closeSession(session: Session, sendCloseFrame: Boolean) {
        if (!session.closed.compareAndSet(false, true)) return
        if (sendCloseFrame && session.output != null) {
            runCatching { writeFrame(session, OPCODE_CLOSE, ByteArray(0)) }
        }
        runCatching { session.socket?.close() }
    }

    private fun computeAcceptKey(secKey: String): String {
        val digest = MessageDigest.getInstance("SHA-1")
        val hash = digest.digest((secKey + WS_GUID).toByteArray(Charsets.US_ASCII))
        return Base64.getEncoder().encodeToString(hash)
    }

    private class Session(
        val url: String,
        val onEvent: (AgyRelayEvent) -> Unit,
    ) {
        val closed = AtomicBoolean(false)
        val disconnectedEmitted = AtomicBoolean(false)

        @Volatile
        var socket: Socket? = null

        @Volatile
        var output: OutputStream? = null
    }

    companion object {
        private const val WS_GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        private const val OPCODE_CONTINUATION = 0x0
        private const val OPCODE_TEXT = 0x1
        private const val OPCODE_BINARY = 0x2
        private const val OPCODE_CLOSE = 0x8
        private const val OPCODE_PING = 0x9
        private const val OPCODE_PONG = 0xA
        private const val MAX_HTTP_LINE_BYTES = 8 * 1024
        private const val MAX_HTTP_HEADERS = 100
        private const val MAX_INCOMING_FRAME_BYTES = 1024 * 1024
    }
}
