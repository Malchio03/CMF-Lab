package dev.cmflab.companion

import android.content.Context
import android.os.Handler

/** Carries frames to and from the watch. All calls, in both directions, happen on the service's thread. */
interface Transport {
    interface Listener {
        fun onState(state: LinkState)
        fun onFrame(frame: ByteArray)
    }

    fun start()
    fun stop()
    fun send(frames: List<ByteArray>)
}

enum class LinkState { BLUETOOTH_OFF, CONNECTING, LINKED, UNSUPPORTED }

typealias TransportFactory = (Context, Handler, Store, Transport.Listener) -> Transport
