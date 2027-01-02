package com.stannum.sslvpn.vpn

import android.net.VpnService
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import com.stannum.sslvpn.R
import com.stannum.sslvpn.StannumApp
import uniffi.stannum_android_ffi.MobileConnectionStatus

class StannumTileService : TileService() {

    override fun onStartListening() {
        super.onStartListening()
        syncTile()
    }

    override fun onClick() {
        super.onClick()
        val repo = (application as StannumApp).repository
        val snap = repo.snapshot.value
        if (!snap.authenticated) {
            return
        }
        if (snap.status == MobileConnectionStatus.ONLINE) {
            StannumVpnService.startDisconnect(this)
        } else if (snap.status == MobileConnectionStatus.OFFLINE && VpnService.prepare(this) == null) {
            StannumVpnService.startConnect(this)
        }
        syncTile()
    }

    private fun syncTile() {
        val tile = qsTile ?: return
        val snap = (application as StannumApp).repository.snapshot.value
        tile.state = when {
            !snap.authenticated -> Tile.STATE_UNAVAILABLE
            snap.status == MobileConnectionStatus.ONLINE -> Tile.STATE_ACTIVE
            else -> Tile.STATE_INACTIVE
        }
        tile.label = when (snap.status) {
            MobileConnectionStatus.ONLINE -> getString(R.string.status_online)
            MobileConnectionStatus.CONNECTING -> getString(R.string.status_connecting)
            else -> getString(R.string.app_name)
        }
        tile.updateTile()
    }
}
