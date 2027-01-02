package com.stannum.sslvpn.vpn

import android.app.Notification
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import androidx.core.app.NotificationCompat
import com.stannum.sslvpn.R
import com.stannum.sslvpn.StannumApp
import com.stannum.sslvpn.ui.MainActivity
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileAssignedTunnel
import uniffi.stannum_android_ffi.MobileTunnelMode

class StannumVpnService : VpnService() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_DISCONNECT -> {
                scope.launch {
                    (application as StannumApp).repository.disconnect()
                    stopForeground(STOP_FOREGROUND_REMOVE)
                    stopSelf()
                }
                return START_NOT_STICKY
            }
            ACTION_CONNECT -> {
                startForeground(NOTIF_ID, buildNotification(getString(R.string.status_connecting)))
                scope.launch { connectFlow() }
                return START_STICKY
            }
            else -> return START_NOT_STICKY
        }
    }

    private suspend fun connectFlow() {
        val repo = (application as StannumApp).repository
        val assigned = repo.dialTunnel().getOrElse {
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return
        }

        val pfd = establishTunnelInterface(assigned, repo.snapshot.value.tunnelMode)
        if (pfd == null) {
            repo.abortPendingDial()
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return
        }

        // Hand exclusive FD ownership to Rust `stannum-core` (`TunDevice::from_raw_fd`).
        val rawFd = pfd.detachFd()
        val attached = repo.attachTunFd(rawFd)
        if (attached.isFailure) {
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return
        }

        val notifMgr = getSystemService(android.app.NotificationManager::class.java)
        notifMgr.notify(
            NOTIF_ID,
            buildNotification("${getString(R.string.status_online)} · ${assigned.virtualIp}"),
        )
    }

    private fun establishTunnelInterface(
        assigned: MobileAssignedTunnel,
        mode: MobileTunnelMode,
    ): ParcelFileDescriptor? {
        val builder = Builder()
            .setSession("Stannum SSLVPN")
            .addAddress(assigned.virtualIp, assigned.prefixLen.toInt())
            .setMtu(assigned.mtu.toInt())
            // Exclude own package so QUIC/TLS-TCP gateway sockets never loop back into the TUN.
            .apply {
                runCatching { addDisallowedApplication(packageName) }
            }

        assigned.dnsServers.forEach { dns ->
            runCatching { builder.addDnsServer(dns) }
        }

        if (mode == MobileTunnelMode.GLOBAL) {
            builder.addRoute("0.0.0.0", 0)
        } else {
            assigned.routes.forEach { cidr ->
                val parts = cidr.split("/")
                if (parts.size == 2) {
                    val prefix = parts[1].toIntOrNull()
                    if (prefix != null) {
                        runCatching { builder.addRoute(parts[0], prefix) }
                    }
                }
            }
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            builder.setMetered(false)
        }
        return builder.establish()
    }

    private fun buildNotification(statusText: String): Notification {
        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val stopIntent = PendingIntent.getService(
            this,
            1,
            Intent(this, StannumVpnService::class.java).setAction(ACTION_DISCONNECT),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Builder(this, StannumApp.VPN_CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_vpn_key)
            .setContentTitle(getString(R.string.app_name))
            .setContentText(statusText)
            .setOngoing(true)
            .setContentIntent(openIntent)
            .addAction(0, getString(R.string.action_disconnect), stopIntent)
            .build()
    }

    override fun onRevoke() {
        scope.launch {
            (application as StannumApp).repository.disconnect()
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
        super.onRevoke()
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    companion object {
        const val ACTION_CONNECT = "com.stannum.sslvpn.ACTION_CONNECT"
        const val ACTION_DISCONNECT = "com.stannum.sslvpn.ACTION_DISCONNECT"
        private const val NOTIF_ID = 1001

        fun startConnect(context: Context) {
            val intent = Intent(context, StannumVpnService::class.java).setAction(ACTION_CONNECT)
            context.startForegroundService(intent)
        }

        fun startDisconnect(context: Context) {
            val intent = Intent(context, StannumVpnService::class.java).setAction(ACTION_DISCONNECT)
            context.startService(intent)
        }
    }
}
