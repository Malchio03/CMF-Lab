package dev.cmflab.companion

val createTransport: TransportFactory = ::BleTransport

/** Only debug builds have some. */
val simulators = emptyMap<String, String>()
