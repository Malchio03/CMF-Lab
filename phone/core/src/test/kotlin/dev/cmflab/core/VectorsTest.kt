package dev.cmflab.core

import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import java.security.SecureRandom

class VectorsTest {
    @Test
    fun `valid messages decode and encode`() {
        for (vector in vectors.getJSONObject("messages").getJSONArray("valid").objects()) {
            val name = vector.getString("name")
            assertEquals(vector.message(), Message.decode(vector.bytes("hex")), name)
            assertArrayEquals(vector.bytes("hex"), vector.message().encode(), name)
        }
    }

    @Test
    fun `invalid messages are refused for the right reason`() {
        for (vector in vectors.getJSONObject("messages").getJSONArray("invalid").objects()) {
            val refused = assertThrows<DecodeException>(vector.getString("name")) { Message.decode(vector.bytes("hex")) }
            assertEquals(vector.getString("error").uppercase(), refused.error.name, vector.getString("name"))
        }
    }

    @Test
    fun `codes give the expected keys`() {
        for (vector in vectors.getJSONObject("codes").getJSONArray("valid").objects()) {
            val code = checkNotNull(PairingCode.parse(vector.getString("code")))
            assertArrayEquals(vector.bytes("key"), PairingKey.of(code).toBytes())
        }
        for (vector in vectors.getJSONObject("codes").getJSONArray("invalid").objects()) {
            assertNull(PairingCode.parse(vector.getString("code")), vector.toString())
        }
    }

    /** Plays the recorded watch against a real [WatchSession] and expects the recorded phone, byte for byte. */
    @Test
    fun `the recorded session is reproduced`() {
        val session = vectors.getJSONObject("session")
        val key = PairingKey.fromBytes(session.bytes("key"))
        val (welcome, channel) = Handshake.answer(key, session.bytes("hello"), session.bytes("nonce"))
        assertEquals(HelloId(session.getLong("epoch"), session.getLong("number")), Handshake.readHello(key, session.bytes("hello")))
        assertArrayEquals(session.bytes("welcome"), welcome)
        for (vector in session.getJSONArray("frames").objects()) {
            if (vector.getString("from") == "watch") {
                assertArrayEquals(vector.bytes("plain"), channel.open(vector.bytes("frame")))
            } else {
                assertArrayEquals(vector.bytes("frame"), channel.seal(vector.bytes("plain")))
            }
        }
        // what the watch must refuse is no better for the phone
        for (vector in session.getJSONArray("refused_by_watch").objects()) {
            if (vector.getString("name") != "the watch's own next frame") {
                assertNull(channel.open(vector.bytes("frame")), vector.getString("name"))
            }
        }
    }

    @Test
    fun `transport frames match`() {
        val transport = vectors.getJSONObject("transport")
        val envelope = StubEnvelope(transport.bytes("key"))
        for (vector in transport.getJSONArray("frames").objects()) {
            assertArrayEquals(vector.bytes("frame"), envelope.seal(vector.getInt("opcode"), vector.bytes("plain")))
            val opened = checkNotNull(envelope.open(vector.bytes("frame")))
            assertEquals(vector.getInt("opcode"), opened.opcode)
            assertArrayEquals(vector.bytes("plain"), opened.plain)
        }
    }

    @Test
    fun `random codes are valid and different`() {
        val codes = List(200) { PairingCode.random(SecureRandom()).digits }
        assertEquals(200, codes.toSet().size)
        codes.forEach { assertEquals(it, PairingCode.parse(it)?.digits) }
    }
}
