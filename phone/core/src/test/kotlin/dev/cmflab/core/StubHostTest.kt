package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class StubHostTest {
    private val key = ByteArray(16) { it.toByte() }
    private val watch = StubEnvelope(key)
    private val message = "CL and more".encodeToByteArray()

    private fun ready(): StubHost {
        val host = StubHost(key)
        host.connected(0)
        assertTrue(host.commandNotified(watch.seal(0xB0A7, byteArrayOf(0, 1, 1)), 0).single() is HostStep.Ready)
        return host
    }

    private fun written(steps: List<HostStep>): StubFrame {
        val write = steps.single() as HostStep.Write
        assertEquals(Port.COMMAND, write.port)
        return checkNotNull(watch.open(write.bytes))
    }

    private fun status(code: Int) = watch.seal(0xB0A5, byteArrayOf(code.toByte()))
    private fun messages(vararg names: String) = names.map { it.encodeToByteArray() }

    @Test
    fun `asks for the key, in pieces, and registers`() {
        val host = StubHost(null)
        val ask = host.connected(0).single() as HostStep.Write
        assertEquals(Port.SHELL to "AT GETSECRET\r\n", ask.port to ask.bytes.decodeToString())
        assertTrue(host.shellNotified("GETSECRET:00010203040506".encodeToByteArray(), 1).isEmpty())
        val steps = host.shellNotified("0708090a0b0c0d0e0f,OK".encodeToByteArray(), 2)
        assertArrayEquals(key, (steps[0] as HostStep.LearnedKey).key)
        assertEquals(0x90A7, written(steps.drop(1)).opcode)
    }

    @Test
    fun `an old key is asked for again, then the firmware is not ours`() {
        val host = StubHost(ByteArray(16))
        host.connected(0)
        assertTrue(host.tick(host.wakeAt - 1).isEmpty())
        assertEquals(Port.SHELL, (host.tick(host.wakeAt).single() as HostStep.Write).port)
        host.shellNotified("GETSECRET:000102030405060708090a0b0c0d0e0f,OK".encodeToByteArray(), 4000)
        assertEquals(listOf(HostStep.Unsupported), host.tick(host.wakeAt))
        assertEquals(Long.MAX_VALUE, host.wakeAt)
    }

    @Test
    fun `one message at a time, in order`() {
        val host = ready()
        assertArrayEquals(byteArrayOf(-1) + "a".encodeToByteArray(), written(host.send(messages("a", "b"), 0)).plain)
        assertTrue(host.send(messages("c"), 0).isEmpty())
        assertEquals("b", written(host.commandNotified(status(0), 1)).plain.drop(1).toByteArray().decodeToString())
        assertEquals("c", written(host.commandNotified(status(0), 2)).plain.drop(1).toByteArray().decodeToString())
        assertTrue(host.commandNotified(status(0), 3).isEmpty())
        assertEquals(Long.MAX_VALUE, host.wakeAt)
    }

    @Test
    fun `a full inbox is tried again and keeps the order`() {
        val host = ready()
        host.send(messages("a", "b"), 0)
        assertTrue(host.commandNotified(status(StubHost.FULL), 10).isEmpty())
        assertEquals("a", written(host.tick(host.wakeAt)).plain.drop(1).toByteArray().decodeToString())
    }

    @Test
    fun `without a reply a message is not sent again`() {
        val host = ready()
        host.send(messages("a", "b"), 0)
        assertEquals("b", written(host.tick(host.wakeAt)).plain.drop(1).toByteArray().decodeToString())
    }

    @Test
    fun `a closed app empties the queue, and old messages are given up`() {
        val host = ready()
        host.send(messages("a", "b"), 0)
        assertTrue(host.commandNotified(status(StubHost.NO_APP), 1).isEmpty())
        written(host.send(messages("c"), 1))
        host.commandNotified(status(StubHost.PAUSED), 2)
        assertTrue(host.tick(StubHost.GIVE_UP_MS + 10).isEmpty())
    }

    @Test
    fun `events are put together, and the answer goes to the slot they came from`() {
        val host = ready()
        val event = watch.seal(0xB0A6, byteArrayOf(0, 5) + message)
        assertTrue(host.commandNotified(event.copyOf(20), 0).isEmpty())
        val received = host.commandNotified(event.copyOfRange(20, event.size), 0).single() as HostStep.Received
        assertArrayEquals(message, received.message)
        assertEquals(5, written(host.send(messages("a"), 0)).plain[0])
    }

    @Test
    fun `the manufacturer's frames and noise are skipped`() {
        val host = ready()
        val other = StubEnvelope(ByteArray(16) { 9 }).seal(0xB0A6, byteArrayOf(0, 5) + message)
        val noise = byteArrayOf(1, 2, 0xF5.toByte(), -1, -1, 3)
        val ours = watch.seal(0xB0A6, byteArrayOf(0, 5) + message)
        assertEquals(1, host.commandNotified(noise + other + ours, 0).size)
    }

    @Test
    fun `nothing is sent before the watch answered, nor after it left`() {
        val host = StubHost(key)
        host.connected(0)
        assertTrue(host.send(messages("a"), 0).isEmpty())
        val used = ready()
        used.disconnected()
        assertTrue(used.send(messages("a"), 0).isEmpty())
    }
}
