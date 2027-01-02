package com.stannum.sslvpn.data

import android.content.ComponentName
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.service.quicksettings.TileService
import com.stannum.sslvpn.ui.components.ToastMessage
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.theme.ThemeMode
import com.stannum.sslvpn.vpn.StannumTileService
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.stannum_android_ffi.MobileAdminSnapshot
import uniffi.stannum_android_ffi.MobileAdminUserDetail
import uniffi.stannum_android_ffi.MobileAssignedTunnel
import uniffi.stannum_android_ffi.MobileBehaviorAuditResponse
import uniffi.stannum_android_ffi.MobileCertChallenge
import uniffi.stannum_android_ffi.MobileConnectionStatus
import uniffi.stannum_android_ffi.MobileEventListener
import uniffi.stannum_android_ffi.MobileException
import uniffi.stannum_android_ffi.MobileProxyMode
import uniffi.stannum_android_ffi.MobileSnapshot
import uniffi.stannum_android_ffi.MobileSplitRule
import uniffi.stannum_android_ffi.MobileTrafficAnalytics
import uniffi.stannum_android_ffi.MobileTunnelEngine
import uniffi.stannum_android_ffi.MobileTunnelMode
import uniffi.stannum_android_ffi.MobileUpdateCheck
import uniffi.stannum_android_ffi.StannumMobileClient
import java.io.File
import java.io.FileOutputStream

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
    private val prefs = context.getSharedPreferences("stannum_ui_prefs", Context.MODE_PRIVATE)
    private val avatarFile = File(context.filesDir, "avatar.png")
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    private val _snapshot = MutableStateFlow(client.getSnapshot())
    val snapshot: StateFlow<MobileSnapshot> = _snapshot.asStateFlow()

    private val _stage = MutableStateFlow(StageNotice())
    val stage: StateFlow<StageNotice> = _stage.asStateFlow()

    private val _toast = MutableStateFlow<ToastMessage?>(null)
    val toast: StateFlow<ToastMessage?> = _toast.asStateFlow()

    private val _pendingCertChallenge = MutableStateFlow<MobileCertChallenge?>(null)
    val pendingCertChallenge: StateFlow<MobileCertChallenge?> = _pendingCertChallenge.asStateFlow()

    private val _updateCheck = MutableStateFlow<MobileUpdateCheck?>(null)
    val updateCheck: StateFlow<MobileUpdateCheck?> = _updateCheck.asStateFlow()

    private val _forceUpdateNotice = MutableStateFlow<String?>(null)
    val forceUpdateNotice: StateFlow<String?> = _forceUpdateNotice.asStateFlow()

    private val _themeMode = MutableStateFlow(ThemeMode.fromKey(prefs.getString(KEY_THEME, "system")))
    val themeMode: StateFlow<ThemeMode> = _themeMode.asStateFlow()

    private val _avatarBitmap = MutableStateFlow<Bitmap?>(loadSavedAvatar())
    val avatarBitmap: StateFlow<Bitmap?> = _avatarBitmap.asStateFlow()

    private val _adminSnapshot = MutableStateFlow<MobileAdminSnapshot?>(null)
    val adminSnapshot: StateFlow<MobileAdminSnapshot?> = _adminSnapshot.asStateFlow()

    private val _restoringSession = MutableStateFlow(client.hasSavedSession())
    val restoringSession: StateFlow<Boolean> = _restoringSession.asStateFlow()

    init {
        client.setListener(this)
        if (_restoringSession.value) {
            scope.launch { restoreSessionOnStartup() }
        }
    }

    private suspend fun restoreSessionOnStartup() {
        try {
            runCatching { client.restoreSession() }
                .onSuccess { restored -> _snapshot.value = restored }
                .onFailure { err ->
                    when (err) {
                        is MobileException.ForceUpdateRequired -> {
                            _forceUpdateNotice.value = err.displayMessage()
                        }
                        is MobileException.Banned, is MobileException.AuthFailed -> {
                            showToast(err.displayMessage() ?: "登录已过期，请重新登录", ToastTone.ERROR)
                        }
                        else -> Unit
                    }
                }
        } finally {
            _restoringSession.value = false
        }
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
        if (stage == "connected") {
            scope.launch {
                delay(900)
                if (_stage.value.stage == "connected") {
                    _stage.value = StageNotice()
                }
            }
        }
    }

    override fun onDisconnected(reason: String, unexpected: Boolean) {
        if (unexpected && reason.isNotBlank()) {
            showToast(reason, ToastTone.ERROR)
        }
    }

    fun showToast(text: String, tone: ToastTone = ToastTone.INFO) {
        if (text.isBlank()) return
        _toast.value = ToastMessage(text = text, tone = tone)
    }

    fun dismissToast() {
        _toast.value = null
    }

    fun clearUpdateCheck() {
        _updateCheck.value = null
    }

    fun clearForceUpdateNotice() {
        _forceUpdateNotice.value = null
    }

    fun setThemeMode(mode: ThemeMode) {
        _themeMode.value = mode
        prefs.edit().putString(KEY_THEME, mode.key).apply()
    }

    fun getAdminRefreshSec(): Int = prefs.getInt(KEY_ADMIN_REFRESH, 5)

    fun setAdminRefreshSec(sec: Int) {
        prefs.edit().putInt(KEY_ADMIN_REFRESH, sec).apply()
    }

    fun getSavedPassword(): String = prefs.getString(KEY_SAVED_PWD, "") ?: ""

    private fun savePasswordIfNeeded(remember: Boolean, pwd: String) {
        if (remember && pwd.isNotEmpty()) {
            prefs.edit().putString(KEY_SAVED_PWD, pwd).apply()
        } else {
            prefs.edit().remove(KEY_SAVED_PWD).apply()
        }
    }

    private fun loadSavedAvatar(): Bitmap? =
        if (avatarFile.exists()) runCatching { BitmapFactory.decodeFile(avatarFile.absolutePath) }.getOrNull()
        else null

    suspend fun saveAvatarFromUri(uri: Uri): Result<Bitmap> = withContext(Dispatchers.IO) {
        runCatching {
            val raw = context.contentResolver.openInputStream(uri)?.use { stream ->
                BitmapFactory.decodeStream(stream)
            } ?: error("无法读取图片")
            val targetSize = 256
            val ratio = minOf(targetSize.toFloat() / raw.width, targetSize.toFloat() / raw.height, 1f)
            val scaled = Bitmap.createScaledBitmap(
                raw,
                (raw.width * ratio).toInt().coerceAtLeast(1),
                (raw.height * ratio).toInt().coerceAtLeast(1),
                true,
            )
            FileOutputStream(avatarFile).use { out ->
                scaled.compress(Bitmap.CompressFormat.PNG, 92, out)
            }
            _avatarBitmap.value = scaled
            scaled
        }
    }

    suspend fun login(
        server: String,
        account: String,
        password: String,
        rememberPassword: Boolean,
        autoLogin: Boolean,
    ): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            _forceUpdateNotice.value = null
            client.login(server, account, password, rememberPassword, autoLogin)
        }.onSuccess {
            savePasswordIfNeeded(rememberPassword || autoLogin, password)
            _snapshot.value = it
        }.onFailure { err ->
            _stage.value = StageNotice()
            when (err) {
                is MobileException.CertTrustRequired -> {
                    _pendingCertChallenge.value = client.getPendingCertChallenge(server)
                }
                is MobileException.ForceUpdateRequired -> {
                    _forceUpdateNotice.value = err.displayMessage()
                }
                else -> {
                    showToast(err.displayMessage() ?: "登录失败", ToastTone.ERROR)
                }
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
            client.register(server, account, password, activationCode)
        }.onFailure { err ->
            if (err is MobileException.CertTrustRequired) {
                _pendingCertChallenge.value = client.getPendingCertChallenge(server)
            } else {
                showToast(err.displayMessage() ?: "注册失败", ToastTone.ERROR)
            }
        }
    }

    suspend fun logout(clearSavedPassword: Boolean): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            client.logout(clearSavedPassword)
        }.onSuccess {
            if (clearSavedPassword) {
                prefs.edit().remove(KEY_SAVED_PWD).apply()
            }
            _adminSnapshot.value = null
            _snapshot.value = it
        }.onFailure { err ->
            showToast(err.displayMessage() ?: "退出失败", ToastTone.ERROR)
        }
    }

    suspend fun changePassword(newPassword: String): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            client.changePassword(newPassword)
        }.onSuccess {
            if (prefs.contains(KEY_SAVED_PWD)) {
                savePasswordIfNeeded(true, newPassword)
            }
        }.onFailure { err ->
            showToast(err.displayMessage() ?: "修改密码失败", ToastTone.ERROR)
        }
    }

    suspend fun unbindDevice(): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            client.unbindDevice()
        }.onSuccess {
            _snapshot.value = it
        }.onFailure { err ->
            showToast(err.displayMessage() ?: "解绑失败", ToastTone.ERROR)
        }
    }

    suspend fun checkUpdate(serverOverride: String? = null): Result<MobileUpdateCheck> =
        withContext(Dispatchers.IO) {
            runCatching {
                client.checkUpdate(serverOverride)
            }.onSuccess {
                _updateCheck.value = it
            }.onFailure { err ->
                showToast(err.displayMessage() ?: "检查更新失败", ToastTone.ERROR)
            }
        }

    suspend fun dialTunnel(): Result<MobileAssignedTunnel> = withContext(Dispatchers.IO) {
        runCatching {
            client.dialTunnel()
        }.onFailure { err ->
            showToast(err.displayMessage() ?: "建立隧道失败", ToastTone.ERROR)
        }
    }

    suspend fun attachTunFd(rawFd: Int): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            client.attachTunFd(rawFd)
        }.onSuccess {
            _snapshot.value = it
        }.onFailure { err ->
            showToast(err.displayMessage() ?: "配置虚拟网卡失败", ToastTone.ERROR)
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
            showToast(err.displayMessage() ?: "更新设置失败", ToastTone.ERROR)
        }
    }

    suspend fun setDebugMode(enabled: Boolean): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            client.setDebugMode(enabled)
        }.onSuccess {
            _snapshot.value = it
        }.onFailure { err ->
            showToast(err.displayMessage() ?: "切换调试模式失败", ToastTone.ERROR)
        }
    }

    suspend fun updateSplitRules(
        defaultAction: MobileProxyMode,
        rules: List<MobileSplitRule>,
    ): Result<MobileSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            client.updateSplitRules(defaultAction, rules)
        }.onSuccess {
            _snapshot.value = it
        }.onFailure { err ->
            showToast(err.displayMessage() ?: "保存分流规则失败", ToastTone.ERROR)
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
            client.trustServerCertificate(server, expectedSpkiSha256)
        }.onSuccess {
            _pendingCertChallenge.value = null
            _snapshot.value = it
        }.onFailure { err ->
            showToast(err.displayMessage() ?: "保存证书失败", ToastTone.ERROR)
        }
    }

    fun rejectServerCertificate(server: String) {
        client.rejectServerCertificate(server)
        _pendingCertChallenge.value = null
    }

    suspend fun exportLogs(): Result<String> = withContext(Dispatchers.IO) {
        runCatching { client.exportLogs() }
    }

    suspend fun fetchAdminSnapshot(): Result<MobileAdminSnapshot> = withContext(Dispatchers.IO) {
        runCatching {
            client.getAdminSnapshot()
        }.onSuccess {
            _adminSnapshot.value = it
        }.onFailure { err ->
            showToast(err.displayMessage() ?: "加载管理面板失败", ToastTone.ERROR)
        }
    }

    suspend fun adminGenerateLicenses(
        count: UInt,
        durationDays: UInt,
        quotaGb: UInt,
        unlimitedDuration: Boolean,
        unlimitedTraffic: Boolean,
    ): Result<MobileAdminSnapshot> = runAdminOp {
        client.adminGenerateLicenses(count, durationDays, quotaGb, unlimitedDuration, unlimitedTraffic)
    }

    suspend fun adminRevokeLicense(code: String): Result<MobileAdminSnapshot> = runAdminOp {
        client.adminRevokeLicense(code)
    }

    suspend fun adminDeleteLicense(code: String): Result<MobileAdminSnapshot> = runAdminOp {
        client.adminDeleteLicense(code)
    }

    suspend fun adminEditUser(
        username: String,
        role: String,
        daysRemaining: Int?,
        newPassword: String?,
        speedLimitOverrideMbs: Int?,
    ): Result<MobileAdminSnapshot> = runAdminOp {
        client.adminEditUser(username, role, daysRemaining, newPassword, speedLimitOverrideMbs)
    }

    suspend fun adminGetUserDetail(username: String): Result<MobileAdminUserDetail> =
        withContext(Dispatchers.IO) {
            runCatching { client.adminGetUserDetail(username) }
                .onFailure { err -> showToast(err.displayMessage() ?: "读取用户详情失败", ToastTone.ERROR) }
        }

    suspend fun adminRevokeUserLicense(username: String, code: String): Result<MobileAdminSnapshot> =
        runAdminOp { client.adminRevokeUserLicense(username, code) }

    suspend fun adminResetUser(
        username: String,
        resetTraffic: Boolean,
        resetDuration: Boolean,
        resetDevices: Boolean,
    ): Result<MobileAdminSnapshot> = runAdminOp {
        client.adminResetUser(username, resetTraffic, resetDuration, resetDevices)
    }

    suspend fun adminToggleUserDeviceBan(
        username: String,
        deviceHash: String,
    ): Result<MobileAdminSnapshot> = runAdminOp {
        client.adminToggleUserDeviceBan(username, deviceHash)
    }

    suspend fun adminRemoveUserDevice(
        username: String,
        deviceHash: String,
    ): Result<MobileAdminSnapshot> = runAdminOp {
        client.adminRemoveUserDevice(username, deviceHash)
    }

    suspend fun adminToggleUserStatus(username: String): Result<MobileAdminSnapshot> =
        runAdminOp { client.adminToggleUserStatus(username) }

    suspend fun adminKickUser(username: String): Result<MobileAdminSnapshot> =
        runAdminOp { client.adminKickUser(username) }

    suspend fun adminUpdateDns(dnsServers: List<String>): Result<MobileAdminSnapshot> =
        runAdminOp { client.adminUpdateDns(dnsServers) }

    suspend fun adminGetTrafficAnalytics(range: String): Result<MobileTrafficAnalytics> =
        withContext(Dispatchers.IO) {
            runCatching { client.adminGetTrafficAnalytics(range) }
        }

    suspend fun adminGetBehaviorAudit(
        username: String?,
        range: String,
        query: String?,
        limit: UInt = 200u,
    ): Result<MobileBehaviorAuditResponse> = withContext(Dispatchers.IO) {
        runCatching { client.adminGetBehaviorAudit(username, range, query, limit) }
    }

    private suspend fun runAdminOp(block: () -> MobileAdminSnapshot): Result<MobileAdminSnapshot> =
        withContext(Dispatchers.IO) {
            runCatching(block)
                .onSuccess { _adminSnapshot.value = it }
                .onFailure { err -> showToast(err.displayMessage() ?: "操作失败", ToastTone.ERROR) }
        }

    fun isConnected(): Boolean = _snapshot.value.status == MobileConnectionStatus.ONLINE

    companion object {
        private const val KEY_THEME = "theme_mode"
        private const val KEY_ADMIN_REFRESH = "admin_refresh_sec"
        private const val KEY_SAVED_PWD = "saved_password"
    }
}

private fun Throwable.displayMessage(): String? =
    message?.removePrefix("detail=")?.ifBlank { message }
