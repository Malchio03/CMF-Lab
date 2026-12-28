package dev.cmflab.companion

import android.content.Context
import android.os.Handler
import android.util.Log
import java.io.IOException
import java.net.Socket
import kotlin.concurrent.thread

/** Debug builds can also talk to the SDK's simulator, if the "watch" is an address like `sim:10.0.2.2:7070`. */
val createTransport: TransportFactory = { context, handler, store, listener ->
    if (store.watch?.startsWith(SimulatorTransport.PREFIX) == true) {
        SimulatorTransport(context, handler, store, listener)
    } else {
        BleTransport(context, handler, store, listener)
    }
}

/**
 * Devices to choose from besides the paired ones. On a phone with a cable, `adb reverse tcp:7070 tcp:7070` makes the
 * computer's port one of its own.
 */
val simulators = mapOf(SimulatorTransport.PREFIX + "127.0.0.1:7070" to "Simulator (USB, port 7070)")

/** Frames as lines of hex over TCP, as `scripts/sim --tcp` speaks. From an emulator, 10.0.2.2 is the computer. */
class SimulatorTransport(
    @Suppress("unused") private val context: Context,
    private val handler: Handler,
    private val store: Store,
    private val listener: Transport.Listener,
) : Transport {
    @Volatile private var socket: Socket? = null
    @Volatile private var running = true

    override fun start() {
        val (host, port) = checkNotNull(store.watch).removePrefix(PREFIX).split(":")
        listener.onState(LinkState.CONNECTING)
        thread(name = "simulator") {
            while (running) {
                try {
                    Socket(host, port.toInt()).use(::read)
                } catch (failed: IOException) {
                    Log.i(TAG, "no simulator: ${failed.message}")
                }
                handler.post { if (running) listener.onState(LinkState.CONNECTING) }
                Thread.sleep(RETRY_MS)
            }
        }
    }

    private fun read(connected: Socket) {
        socket = connected
        handler.post { listener.onState(LinkState.LINKED) }
        connected.getInputStream().bufferedReader().forEachLine { line ->
            handler.post { if (running) listener.onFrame(line.trim().hexToByteArray()) }
        }
    }

    override fun send(frames: List<ByteArray>) {
        if (frames.isEmpty()) return
        val lines = frames.joinToString("") { it.toHexString() + "\n" }.encodeToByteArray()
        try {
            socket?.getOutputStream()?.write(lines)
        } catch (failed: IOException) {
            Log.i(TAG, "send failed: ${failed.message}")
        }
    }

    override fun stop() {
        running = false
        socket?.close()
    }

    companion object {
        const val PREFIX = "sim:"
        private const val TAG = "SimulatorTransport"
        private const val RETRY_MS = 500L
    }
}
