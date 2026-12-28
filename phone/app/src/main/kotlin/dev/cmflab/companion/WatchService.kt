package dev.cmflab.companion

import android.Manifest.permission.BLUETOOTH_CONNECT
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE
import android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.SystemClock
import android.service.notification.StatusBarNotification
import android.util.Log
import dev.cmflab.core.Destination
import dev.cmflab.core.Fix
import dev.cmflab.core.GuidanceFeature
import dev.cmflab.core.MessagesFeature
import dev.cmflab.core.MusicFeature
import dev.cmflab.core.NavigationFeature
import dev.cmflab.core.Place
import dev.cmflab.core.Progress
import dev.cmflab.core.Travel
import dev.cmflab.core.WatchSession
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

enum class ConnectionStatus(val text: Int) {
    OFF(R.string.status_off),
    BLUETOOTH_OFF(R.string.status_bluetooth_off),
    CONNECTING(R.string.status_connecting),
    /** The firmware answers, but no session is open: the watch app is closed, or not paired. */
    LINKED(R.string.status_linked),
    OPEN(R.string.status_open),
    UNSUPPORTED(R.string.status_unsupported),
}

/** Where the user is going, for the companion's own screen. */
data class TripStatus(val name: String, val progress: Progress)

/**
 * Keeps the connection while the companion is not on the screen. A foreground service, because Android stops ordinary
 * background work after minutes; its notification is how the user sees that it is running.
 *
 * One thread, [thread], owns the session and the transport, so neither needs locks. What the user sees is changed on the
 * main thread, where the service also ends: nothing can be shown after its end.
 */
class WatchService : Service(), Transport.Listener, NotificationAccess.Observer {
    private var thread: HandlerThread? = null
    private lateinit var handler: Handler
    private lateinit var transport: Transport
    private var session: WatchSession? = null
    private var link = LinkState.CONNECTING
    private lateinit var store: Store
    private lateinit var media: MediaSessions
    private lateinit var conversations: Conversations
    private lateinit var navigation: NavigationFeature
    private lateinit var guidance: GuidanceFeature
    private lateinit var otherNavigation: OtherNavigation
    private lateinit var locations: Locations
    private lateinit var voice: Voice
    private var access: NotificationAccess? = null

    /** Main thread: whether Android was told that this service uses the position. */
    private var locating = false

    override fun onCreate() {
        super.onCreate()
        if (checkSelfPermission(BLUETOOTH_CONNECT) != PERMISSION_GRANTED) {
            stopSelf() // revoked while the service ran, and Android started it again
            return
        }
        val thread = HandlerThread("watch").apply { start() }
        this.thread = thread
        handler = Handler(thread.looper)
        store = Store(this)
        voice = Voice(this, store, handler)
        val maps = MapServers(store) { handler.post(it) }
        navigation = NavigationFeature(maps, voice::say, ::navigated)
        guidance = GuidanceFeature(maps, onChange = ::navigated)
        otherNavigation = OtherNavigation(guidance::show)
        locations = Locations(this, handler, ::moved)
        val generation = store.generation
        session = store.pairing?.let { WatchSession(it, features(), SystemClock::elapsedRealtime) { id -> store.remember(generation, id) } }
        media = MediaSessions(this, store, handler, ::changed)
        conversations = Conversations(this, store, handler, { access?.conversationName(it) }, ::changed)
        transport = createTransport(this, handler, store, this)
        showInForeground(ConnectionStatus.CONNECTING)
        handler.post(conversations::start)
        handler.post(transport::start)
        NotificationAccess.observe(this)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (thread != null && intent?.action == TRIP) {
            val (destination, travel) = readTrip(intent)
            // Now, while the companion is on the screen: a service that starts to use the position later may not.
            locating = destination != null && Locations.isAllowed(this)
            showInForeground(status.value)
            handler.post { navigation.go(destination, travel) }
        }
        if (thread != null && intent?.action == MESSAGES) handler.post {
            if (store.showMessages) conversations.present(access?.present().orEmpty()) else conversations.forget()
        }
        return START_STICKY // without the trip, which is not stored anywhere
    }

    private fun showInForeground(status: ConnectionStatus) {
        val types = FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE or if (locating) FOREGROUND_SERVICE_TYPE_LOCATION else 0
        startForeground(NOTIFICATION, notification(status), types)
    }

    override fun onDestroy() {
        NotificationAccess.ignore(this)
        thread?.let {
            handler.post {
                if (access != null) media.stop()
                conversations.stop()
                locations.follow(false)
                voice.stop()
                transport.stop()
                it.quitSafely()
            }
        }
        thread = null
        status.value = ConnectionStatus.OFF
        currentTrip.value = null
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onState(state: LinkState) {
        link = state
        if (state != LinkState.LINKED) session?.linkLost()
        publish()
    }

    override fun onFrame(frame: ByteArray) {
        val answer = session?.receive(frame) ?: return
        transport.send(answer)
        publish()
    }

    override fun onAccess(access: NotificationAccess?) {
        handler.post {
            if (this.access != null) media.stop()
            this.access = access
            if (access != null) media.start()
            otherNavigation.present(access?.present().orEmpty())
            when {
                access != null -> conversations.present(access.present())
                // Android also ends the access for a while by itself; only the user takes it back
                !NotificationAccess.isGranted(this) -> conversations.forget()
            }
        }
    }

    override fun onPosted(notification: StatusBarNotification) {
        handler.post {
            conversations.posted(notification)
            otherNavigation.posted(notification)
        }
    }

    override fun onRemoved(notification: StatusBarNotification) {
        handler.post {
            conversations.removed(notification)
            otherNavigation.removed(notification)
        }
    }

    private fun changed() {
        session?.changed()?.let(transport::send)
    }

    private fun moved(fix: Fix) {
        navigation.moved(fix, SystemClock.elapsedRealtime())
        guidance.moved(fix, SystemClock.elapsedRealtime())
    }

    private fun navigated() {
        changed()
        // a trip in Google Maps begins while the companion is closed, and then Android wants more than the usual permission
        val always = guidance.needsPositions && Locations.isAlwaysAllowed(this)
        val needed = navigation.needsPositions || always
        locations.follow(needed)
        if (navigation.destination == null) voice.stop()
        val trip = navigation.destination?.let { TripStatus(it.name, navigation.progress) }
        mainExecutor.execute {
            if (thread == null) return@execute
            currentTrip.value = trip
            if (locating && !needed || !locating && always) {
                locating = needed
                showInForeground(status.value)
            }
        }
    }

    private fun features() = listOf(
        MusicFeature { media.players },
        guidance, // first: the user started it outside of the companion, and it is what the phone shows
        navigation,
        MessagesFeature(store::quickReplies) { conversations.chats },
    )

    private fun publish() {
        val now = when (link) {
            LinkState.BLUETOOTH_OFF -> ConnectionStatus.BLUETOOTH_OFF
            LinkState.CONNECTING -> ConnectionStatus.CONNECTING
            LinkState.UNSUPPORTED -> ConnectionStatus.UNSUPPORTED
            LinkState.LINKED -> if (session?.isOpen == true) ConnectionStatus.OPEN else ConnectionStatus.LINKED
        }
        mainExecutor.execute {
            if (thread == null || status.value == now) return@execute
            status.value = now
            Log.i(TAG, "connection: $now")
            getSystemService(NotificationManager::class.java).notify(NOTIFICATION, notification(now))
        }
    }

    private fun notification(status: ConnectionStatus): Notification {
        val channel = NotificationChannel(CHANNEL, getString(R.string.channel_name), NotificationManager.IMPORTANCE_LOW)
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        val open = Intent(this, MainActivity::class.java)
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_watch)
            .setContentTitle(getString(status.text))
            .setContentIntent(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE))
            .setContentText(if (locating) getString(R.string.trip_notification) else null)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .build()
    }

    companion object {
        private const val TAG = "WatchService"
        private const val CHANNEL = "connection"
        private const val NOTIFICATION = 1
        private val status = MutableStateFlow(ConnectionStatus.OFF)

        private val currentTrip = MutableStateFlow<TripStatus?>(null)
        private const val TRIP = "trip"
        private const val MESSAGES = "messages"

        val connection: StateFlow<ConnectionStatus> = status.asStateFlow()
        val trip: StateFlow<TripStatus?> = currentTrip.asStateFlow()

        /** Shows the way on the watch. To be called while the companion is on the screen. */
        fun go(context: Context, destination: Destination, travel: Travel) {
            context.startService(
                Intent(context, WatchService::class.java).setAction(TRIP).putExtra("name", destination.name)
                    .putExtra("latitude", destination.place.latitude).putExtra("longitude", destination.place.longitude)
                    .putExtra("travel", travel.name),
            )
        }

        fun endTrip(context: Context) {
            context.startService(Intent(context, WatchService::class.java).setAction(TRIP))
        }

        /** After the user turned the messages on or off: off also forgets them. To be called while the companion is on the screen. */
        fun messagesChanged(context: Context) {
            if (status.value == ConnectionStatus.OFF) {
                val store = Store(context)
                if (!store.showMessages) ChatFile(context, store).delete()
                return
            }
            context.startService(Intent(context, WatchService::class.java).setAction(MESSAGES))
        }

        private fun readTrip(intent: Intent): Pair<Destination?, Travel> {
            val travel = Travel.valueOf(intent.getStringExtra("travel") ?: return null to Travel.FOOT)
            val place = Place(intent.getDoubleExtra("latitude", 0.0), intent.getDoubleExtra("longitude", 0.0))
            return Destination(intent.getStringExtra("name").orEmpty(), place) to travel
        }

        /** Starts the connection if the user wants it and everything it needs is there. */
        fun startIfWanted(context: Context) {
            val store = Store(context)
            val allowed = context.checkSelfPermission(BLUETOOTH_CONNECT) == PERMISSION_GRANTED
            if (!store.enabled || store.watch == null || store.pairing == null || !allowed) return
            try {
                context.startForegroundService(Intent(context, WatchService::class.java))
            } catch (refused: IllegalStateException) {
                // Android may refuse a start from the background; opening the app starts it
                Log.w(TAG, "could not start in the background", refused)
            }
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, WatchService::class.java))
        }

        /** After a new pairing or another watch: the running session belongs to the old one. */
        fun restart(context: Context) {
            stop(context)
            startIfWanted(context)
        }
    }
}
