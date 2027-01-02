package com.stannum.sslvpn

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.provider.Settings
import com.stannum.sslvpn.data.StannumRepository
import java.io.File
import java.security.MessageDigest

class StannumApp : Application() {
    lateinit var repository: StannumRepository
        private set

    override fun onCreate() {
        super.onCreate()
        ensureNotificationChannel()

        val dataDir = File(filesDir, "data").apply { mkdirs() }
        val logsDir = File(filesDir, "logs").apply { mkdirs() }
        val deviceId = computeAndroidMachineId()
        val deviceName = "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}"
            .trim()
            .ifBlank { "Android" }

        repository = StannumRepository(
            context = this,
            dataDir = dataDir.absolutePath,
            logsDir = logsDir.absolutePath,
            deviceId = deviceId,
            deviceName = deviceName,
        )
    }

    private fun computeAndroidMachineId(): String {
        val rawId = Settings.Secure.getString(contentResolver, Settings.Secure.ANDROID_ID)
            ?: "unknown"
        val digest = MessageDigest.getInstance("MD5")
            .digest("OS=AND|ANDROID_ID=$rawId".toByteArray(Charsets.UTF_8))
        val hex = digest.joinToString("") { "%02X".format(it) }
        return "SN-AND-$hex"
    }

    private fun ensureNotificationChannel() {
        val manager = getSystemService(NotificationManager::class.java)
        val channel = NotificationChannel(
            VPN_CHANNEL_ID,
            getString(R.string.notif_channel_name),
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = getString(R.string.notif_channel_desc)
            setShowBadge(false)
        }
        manager.createNotificationChannel(channel)
    }

    companion object {
        const val VPN_CHANNEL_ID = "stannum_vpn_status"
    }
}
