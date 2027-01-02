package com.stannum.sslvpn

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.media.MediaDrm
import android.os.Build
import android.provider.Settings
import com.stannum.sslvpn.data.StannumRepository
import java.io.File
import java.security.MessageDigest
import java.util.UUID

class StannumApp : Application() {
    lateinit var repository: StannumRepository
        private set

    override fun onCreate() {
        super.onCreate()
        ensureNotificationChannel()

        val dataDir = File(filesDir, "data").apply { mkdirs() }
        val logsDir = File(filesDir, "logs").apply { mkdirs() }
        val deviceId = computeAndroidMachineId()
        val deviceName = "${Build.MANUFACTURER} ${Build.MODEL}"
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
        val devicePrefs = getSharedPreferences("stannum_device_prefs", Context.MODE_PRIVATE)
        val cached = devicePrefs.getString(KEY_MACHINE_ID, null)
        if (!cached.isNullOrBlank() && cached.startsWith("SN-AND-") && cached.length == 39) {
            return cached
        }

        val hardwareSeed = readWidevineDeviceId()?.let { "OS=AND|WV_ID=$it" }
            ?: Settings.Secure.getString(contentResolver, Settings.Secure.ANDROID_ID)
                ?.trim()
                ?.takeIf { it.isNotEmpty() && !it.all { ch -> ch == '0' } }
                ?.let { "OS=AND|ANDROID_ID=$it" }
            ?: "OS=AND|UUID=${UUID.randomUUID()}"

        val digest = MessageDigest.getInstance("MD5")
            .digest(hardwareSeed.toByteArray(Charsets.UTF_8))
        val hex = digest.joinToString("") { "%02X".format(it) }
        val machineId = "SN-AND-$hex"
        devicePrefs.edit().putString(KEY_MACHINE_ID, machineId).apply()
        return machineId
    }

    private fun readWidevineDeviceId(): String? = runCatching {
        val widevineUuid = UUID(-0x121074568629b532L, -0x5c37d8232ae2de13L)
        val drm = MediaDrm(widevineUuid)
        try {
            val raw = drm.getPropertyByteArray(MediaDrm.PROPERTY_DEVICE_UNIQUE_ID)
            if (raw.isEmpty()) null else raw.joinToString("") { "%02X".format(it) }
        } finally {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                drm.close()
            } else {
                @Suppress("DEPRECATION")
                drm.release()
            }
        }
    }.getOrNull()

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
        private const val KEY_MACHINE_ID = "stable_machine_id"
    }
}
