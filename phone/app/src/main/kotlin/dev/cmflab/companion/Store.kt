package dev.cmflab.companion

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.core.content.edit
import dev.cmflab.core.HelloId
import dev.cmflab.core.Pairing
import dev.cmflab.core.PairingKey
import dev.cmflab.core.PlayerId
import dev.cmflab.core.Travel
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * What the companion remembers. Secrets are encrypted with a key that never leaves the Android Keystore, so a copy of
 * the file is useless on another device.
 */
class Store(private val context: Context) {
    private val preferences = context.getSharedPreferences("companion", Context.MODE_PRIVATE)

    /** The Bluetooth address of the chosen watch. */
    var watch: String?
        get() = preferences.getString("watch", null)
        set(value) = preferences.edit { putString("watch", value).remove("transport_key") }

    /** Whether the user wants the connection, also after a restart of the phone. */
    var enabled: Boolean
        get() = preferences.getBoolean("enabled", false)
        set(value) = preferences.edit { putBoolean("enabled", value) }

    val pairing: Pairing?
        get() = secret("pairing_key")?.let {
            val last = preferences.getString(helloOf(generation), null)?.split(":")?.map(String::toLong)
            Pairing(PairingKey.fromBytes(it), last?.let { (epoch, number) -> HelloId(epoch, number) } ?: HelloId.NONE)
        }

    /** Off until the user turns it on: the access to notifications was perhaps given for the music. */
    var showMessages: Boolean
        get() = preferences.getBoolean("show_messages", false)
        set(value) = preferences.edit { putBoolean("show_messages", value) }

    /** What the watch offers as answers. */
    var quickReplies: List<String>
        get() = preferences.getString("quick_replies", null)?.lines() ?: context.resources.getStringArray(R.array.quick_replies).toList()
        set(value) = preferences.edit { putString("quick_replies", value.joinToString("\n") { it.replace("\n", " ") }) }

    /** The package of the app behind a player on the watch. */
    fun player(id: PlayerId): String = preferences.getString("player_${id.name}", null) ?: when (id) {
        PlayerId.SPOTIFY -> "com.spotify.music"
        PlayerId.METROLIST -> "com.metrolist.music"
    }

    /** An empty [app] brings the usual one back. */
    fun setPlayer(id: PlayerId, app: String) = preferences.edit { putString("player_${id.name}", app.trim().ifEmpty { null }) }

    /** Whether the directions are also spoken. */
    var speak: Boolean
        get() = preferences.getBoolean("speak", true)
        set(value) = preferences.edit { putBoolean("speak", value) }

    /** Whether the turns of Google Maps become notifications. Off until the user turns it on: CMF Lab on the watch shows them better. */
    var turnAlerts: Boolean
        get() = preferences.getBoolean("turn_alerts", false)
        set(value) = preferences.edit { putBoolean("turn_alerts", value) }

    var travel: Travel
        get() = Travel.entries.find { it.name == preferences.getString("travel", null) } ?: Travel.FOOT
        set(value) = preferences.edit { putString("travel", value.name) }

    fun server(server: MapServer): String = preferences.getString("server_${server.name}", null) ?: server.standard

    /** An empty [address] brings the usual server back. */
    fun setServer(server: MapServer, address: String) =
        preferences.edit { putString("server_${server.name}", address.trim().trimEnd('/').ifEmpty { null }) }

    /** Counts the pairings. The newest HELLO is stored per pairing, so that a service that is stopping cannot write
     * the one of the old watch key over the new pairing, which would then refuse the watch. */
    val generation: Int
        get() = preferences.getInt("generation", 0)

    fun pair(key: PairingKey) = preferences.edit(commit = true) {
        putString("pairing_key", seal(key.toBytes()))
        putInt("generation", generation + 1).remove(helloOf(generation))
    }

    /** Written before it returns: a HELLO must not count twice, not even after a crash. */
    fun remember(generation: Int, id: HelloId) = preferences.edit(commit = true) {
        putString(helloOf(generation), "${id.epoch}:${id.number}")
    }

    /** The key of the SDK firmware's channel. */
    var transportKey: ByteArray?
        get() = secret("transport_key")
        set(value) = preferences.edit { putString("transport_key", value?.let(::seal)) }

    private fun helloOf(generation: Int) = "hello-$generation"

    private fun secret(name: String): ByteArray? = preferences.getString(name, null)?.let {
        try {
            open(it)
        } catch (_: GeneralSecurityException) {
            null // the Keystore was reset: pair again
        }
    }

    private fun seal(plain: ByteArray): String = Base64.encodeToString(encrypt(plain), Base64.NO_WRAP)

    private fun open(sealed: String): ByteArray = decrypt(Base64.decode(sealed, Base64.NO_WRAP))

    fun encrypt(plain: ByteArray): ByteArray {
        val cipher = Cipher.getInstance(AES_GCM).apply { init(Cipher.ENCRYPT_MODE, keystoreKey()) }
        return cipher.iv + cipher.doFinal(plain)
    }

    /** Throws [GeneralSecurityException] if this phone did not encrypt [bytes] or they were changed. */
    fun decrypt(bytes: ByteArray): ByteArray {
        if (bytes.size < IV_SIZE) throw GeneralSecurityException("too short")
        val cipher = Cipher.getInstance(AES_GCM)
        cipher.init(Cipher.DECRYPT_MODE, keystoreKey(), GCMParameterSpec(128, bytes, 0, IV_SIZE))
        return cipher.doFinal(bytes, IV_SIZE, bytes.size - IV_SIZE)
    }

    private fun keystoreKey(): SecretKey {
        val keystore = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        (keystore.getKey(KEY_NAME, null) as SecretKey?)?.let { return it }
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val spec = KeyGenParameterSpec.Builder(KEY_NAME, purposes)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE).apply { init(spec) }.generateKey()
    }

    private companion object {
        const val KEYSTORE = "AndroidKeyStore"
        const val KEY_NAME = "cmflab-store"
        const val AES_GCM = "AES/GCM/NoPadding"
        const val IV_SIZE = 12
    }
}
