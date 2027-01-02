package com.stannum.sslvpn.data

import android.content.ComponentName
import android.content.Context
import android.service.quicksettings.TileService
import com.stannum.sslvpn.vpn.StannumTileService
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import uniffi.stannum_android_ffi.MobileAssignedTunnel
import uniffi.stannum_android_ffi.MobileCertChallenge
import uniffi.stannum_android_ffi.MobileConnectionStatus
import uniffi.stannum_android_ffi.MobileError
import uniffi.stannum_android_ffi.MobileEventListener
import uniffi.stannum_android_ffi.MobileSnapshot
import uniffi.stannum_android_ffi.MobileTunnelEngine
import uniffi.stannum_android_ffi.MobileTunnelMode
import uniffi.stannum_android_ffi.StannumMobileClient

data class StageNotice(
    val stage: String = "",
    val message: String = "",
)

class StannumRepository(
    private val context: Context,
    dataDir: String,
    logsDir: String,
    deviceId: String,
    deviceName: String,
) : MobileEventListener {

    private val client = StannumMobileClient(dataDir, logsDir, deviceId, deviceName)

    private val _snapshot = MutableStateFlow(client.getSnapshot())
    val snapshot: StateFlow<MobileSnapshot> = _snapshot.asStateFlow()

    private val _stage = MutableStateFlow(StageNotice())
    val stage: StateFlow<StageNotice> = _stage.asStateFlow()

    private val _errorMessage = MutableStateFlow<String?>(null)
    val errorMessage: StateFlow<String?> = _errorMessage.asStateFlow()

    private val _pendingCertChallenge = MutableStateFlow<MobileCertChallenge?>(null)
    val pendingCertChallenge: StateFlow<MobileCertChallenge?> = _pendingCertChallenge.asStateFlow()

    init {
        client.setListener(this)
    }

    override fun onSnapshot(snapshot: MobileSnapshot) {
        val prevStatus = _snapshot.value.status
        _snapshot.value = snapshot
        if (prevStatus != snapshot.status) {
            TileService.requestListeningState(
                context,
                ComponentName(context, StannumTileService::class.java),
            )
        }
    }

    override fun onStage(stage: String, message: String) {
        _stage.value = StageNotice(stage, message)
    }

    override fun onDisconnected(reason: String, unexpected: Boolean) {
        if (unexpected && reason.isNotBlank()) {
            _errorMessage.value = reason
        }
    }

    fun clearError() {
        _errorMessage.value = null
    }

    suspend fun login(
        server: String,
        account: String,
        password: String,
        rememberPassword: Boolean,
    ): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            _errorMessage.value = null
            client.login(server, account, password, rememberPassword)
        }.onSuccess {
            _snapshot.value = it
        }.onFailure { err ->
            _stage.value = StageNotice()
            if (err is MobileError.CertTrustRequired) {
                _pendingCertChallenge.value = client.getPendingCertChallenge(server)
            } else {
                _errorMessage.value = (err as? MobileError)?.message ?: err.message
            }
        }
    }

    suspend fun register(
        server: String,
        account: String,
        password: String,
        activationCode: String,
    ): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            _errorMessage.value = null
            client.register(server, account, password, activationCode)
        }.onFailure { err ->
            if (err is MobileError.CertTrustRequired) {
                _pendingCertChallenge.value = client.getPendingCertChallenge(server)
            } else {
                _errorMessage.value = (err as? MobileError)?.message ?: err.message
            }
        }
    }

    suspend fun logout(): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            client.logout()
        }.onSuccess {
            _snapshot.value = it
        }
    }

    suspend fun dialTunnel(): Result<MobileAssignedTunnel> = withContext(Dispatchers.IO) {
        runCatching {
            _errorMessage.value = null
            client.dialTunnel()
        }.onFailure { err ->
            _errorMessage.value = (err as? MobileError)?.message ?: err.message
        }
    }

    suspend fun attachTunFd(rawFd: Int): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            client.attachTunFd(rawFd)
        }.onSuccess {
            _snapshot.value = it
        }.onFailure { err ->
            _errorMessage.value = (err as? MobileError)?.message ?: err.message
        }
    }

    fun abortPendingDial() {
        client.abortPendingDial()
    }

    suspend fun disconnect(): MobileSnapshot = withContext(Dispatchers.IO) {
        val snap = client.disconnect()
        _snapshot.value = snap
        snap
    }

    suspend fun updateSettings(
        engine: MobileTunnelEngine = _snapshot.value.engine,
        tunnelMode: MobileTunnelMode = _snapshot.value.tunnelMode,
        tlsVerify: Boolean = _snapshot.value.tlsVerify,
        autoReconnect: Boolean = _snapshot.value.autoReconnect,
        mtuOptimize: Boolean = _snapshot.value.mtuOptimize,
        language: String = _snapshot.value.language,
    ): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            client.updateSettings(engine, tunnelMode, tlsVerify, autoReconnect, mtuOptimize, language)
        }.onSuccess {
            _snapshot.value = it
        }.onFailure { err ->
            _errorMessage.value = (err as? MobileError)?.message ?: err.message
        }
    }

    suspend fun removeServerHistory(host: String): MobileSnapshot = withContext(Dispatchers.IO) {
        client.removeServerHistory(host).also { _snapshot.value = it }
    }

    suspend fun trustServerCertificate(
        server: String,
        expectedSpkiSha256: String,
    ): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            _errorMessage.value = null
            client.trustServerCertificate(server, expectedSpkiSha256)
        }.onSuccess {
            _pendingCertChallenge.value = null
            _snapshot.value = it
        }.onFailure { err ->
            _errorMessage.value = (err as? MobileError)?.message ?: err.message
        }
    }

    fun rejectServerCertificate(server: String) {
        client.rejectServerCertificate(server)
        _pendingCertChallenge.value = null
    }

    suspend fun exportLogs(): Result<String> = withContext(Dispatchers.IO) {
        runCatching { client.exportLogs() }
    }

    fun isConnected(): Boolean = _snapshot.value.status == MobileConnectionStatus.ONLINE
}
