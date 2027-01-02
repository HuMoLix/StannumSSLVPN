package com.stannum.sslvpn.ui.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.AllInclusive
import androidx.compose.material.icons.rounded.Block
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.PowerSettingsNew
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Timeline
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.GroupSectionLabel
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.InsetGroupedCard
import com.stannum.sslvpn.ui.components.PrimaryActionButton
import com.stannum.sslvpn.ui.components.RoleTagPill
import com.stannum.sslvpn.ui.components.SlidingSegmentedControl
import com.stannum.sslvpn.ui.components.StatusPill
import com.stannum.sslvpn.ui.components.TabularMonoText
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileAdminLicenseStatus
import uniffi.stannum_android_ffi.MobileAdminSnapshot
import uniffi.stannum_android_ffi.MobileAdminUserDetail
import uniffi.stannum_android_ffi.MobileAdminUserItem
import uniffi.stannum_android_ffi.MobileBehaviorAuditResponse
import uniffi.stannum_android_ffi.MobileTrafficAnalytics

private const val INF_DAYS = 1000 * 365
private const val INF_BYTES = 1000L * 1024L * 1024L * 1024L * 1024L

@Composable
fun AdminScreen(
    repository: StannumRepository,
    onBack: () -> Unit,
) {
    val c = LocalStannumColors.current
    val scope = rememberCoroutineScope()
    val adminSnap by repository.adminSnapshot.collectAsState()

    var activeTab by remember { mutableIntStateOf(0) } // 0=lic, 1=users, 2=sys, 3=behavior, 4=audit
    var loading by remember { mutableStateOf(adminSnap == null) }
    var busy by remember { mutableStateOf(false) }
    var errorMsg by remember { mutableStateOf("") }
    var refreshSec by remember { mutableIntStateOf(repository.getAdminRefreshSec()) }
    var behaviorUser by remember { mutableStateOf("all") }
    var trafficAnalytics by remember { mutableStateOf<MobileTrafficAnalytics?>(null) }
    var trafficRange by remember { mutableStateOf("1h") }
    var behaviorTick by remember { mutableIntStateOf(0) }

    val loadFailedText = stringResource(R.string.admin_load_failed)

    suspend fun reload(silent: Boolean = false) {
        if (!silent) loading = true
        val res = repository.fetchAdminSnapshot()
        if (res.isSuccess) {
            errorMsg = ""
            if (activeTab == 2) {
                repository.adminGetTrafficAnalytics(trafficRange).onSuccess { trafficAnalytics = it }
            } else if (activeTab == 3) {
                behaviorTick += 1
            }
        } else if (!silent) {
            errorMsg = res.exceptionOrNull()?.message ?: loadFailedText
        }
        loading = false
    }

    LaunchedEffect(Unit) { reload(false) }
    LaunchedEffect(trafficRange, activeTab) {
        if (activeTab == 2) {
            repository.adminGetTrafficAnalytics(trafficRange).onSuccess { trafficAnalytics = it }
        }
    }
    LaunchedEffect(refreshSec, activeTab) {
        if (refreshSec <= 0) return@LaunchedEffect
        while (true) {
            delay(refreshSec * 1000L)
            if (!busy) reload(silent = true)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        // Top App Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(c.surface)
                .padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = null, tint = c.textPrimary)
                }
                Text(
                    text = stringResource(R.string.admin_title),
                    color = c.textPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
            IconButton(onClick = { scope.launch { reload(false) } }) {
                Icon(Icons.Rounded.Refresh, contentDescription = null, tint = c.textSecondary)
            }
        }

        // Scrollable 5-Tab Strip
        val tabLabels = listOf(
            stringResource(R.string.admin_tab_licenses),
            stringResource(R.string.admin_tab_users),
            stringResource(R.string.admin_tab_system),
            stringResource(R.string.admin_tab_behavior),
            stringResource(R.string.admin_tab_audit),
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(c.surface)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            tabLabels.forEachIndexed { idx, label ->
                val active = activeTab == idx
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(if (active) c.brand else c.subtle)
                        .clickable { activeTab = idx }
                        .padding(horizontal = 14.dp, vertical = 7.dp),
                ) {
                    Text(
                        text = label,
                        color = if (active) Color.White else c.textSecondary,
                        fontSize = 12.5.sp,
                        fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                        maxLines = 1,
                    )
                }
            }
        }
        HorizontalDivider(thickness = 0.5.dp, color = c.borderSubtle)

        // Content Body
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
        ) {
            val snap = adminSnap
            when {
                loading && snap == null -> {
                    Box(modifier = Modifier.fillMaxWidth().padding(48.dp), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator(color = c.brand)
                    }
                }
                errorMsg.isNotBlank() && snap == null -> {
                    Text(errorMsg, color = c.danger, fontSize = 13.5.sp)
                }
                snap != null -> when (activeTab) {
                    0 -> AdminLicensesPane(
                        snap = snap,
                        busy = busy,
                        repository = repository,
                        setBusy = { busy = it },
                    )
                    1 -> AdminUsersPane(
                        snap = snap,
                        busy = busy,
                        repository = repository,
                        setBusy = { busy = it },
                        onInspectBehavior = { username ->
                            behaviorUser = username
                            activeTab = 3
                        },
                    )
                    2 -> AdminSystemPane(
                        snap = snap,
                        analytics = trafficAnalytics,
                        trafficRange = trafficRange,
                        refreshSec = refreshSec,
                        busy = busy,
                        repository = repository,
                        onRangeChange = { trafficRange = it },
                        onRefreshSecChange = {
                            refreshSec = it
                            repository.setAdminRefreshSec(it)
                        },
                        setBusy = { busy = it },
                    )
                    3 -> AdminBehaviorPane(
                        snap = snap,
                        selectedUser = behaviorUser,
                        refreshTick = behaviorTick,
                        repository = repository,
                        onUserChange = { behaviorUser = it },
                    )
                    else -> AdminAuditLogsPane(snap = snap)
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun AdminLicensesPane(
    snap: MobileAdminSnapshot,
    busy: Boolean,
    repository: StannumRepository,
    setBusy: (Boolean) -> Unit,
) {
    val c = LocalStannumColors.current
    val scope = rememberCoroutineScope()
    val clipboard = LocalClipboardManager.current
    val copiedToast = stringResource(R.string.toast_copied)

    var filter by remember { mutableStateOf("all") }
    var search by remember { mutableStateOf("") }
    var genOpen by remember { mutableStateOf(false) }

    val filtered = remember(snap.licenses, filter, search) {
        val q = search.trim().lowercase()
        snap.licenses.filter { lic ->
            val okStatus = when (filter) {
                "unused" -> lic.status == MobileAdminLicenseStatus.UNUSED
                "used" -> lic.status == MobileAdminLicenseStatus.USED
                "revoked" -> lic.status == MobileAdminLicenseStatus.REVOKED
                else -> true
            }
            val okQuery = q.isEmpty() || lic.code.lowercase().contains(q) || (lic.usedBy?.lowercase()?.contains(q) == true)
            okStatus && okQuery
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            StatusPill(
                text = "${snap.licenses.count { it.status == MobileAdminLicenseStatus.UNUSED }} / ${snap.licenses.size}",
                dotColor = c.brand,
            )
            OutlinedButton(
                onClick = { genOpen = true },
                shape = RoundedCornerShape(10.dp),
            ) {
                Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.size(4.dp))
                Text(stringResource(R.string.common_generate), fontSize = 12.5.sp)
            }
        }

        SlidingSegmentedControl(
            options = listOf(
                "all" to stringResource(R.string.common_all),
                "unused" to stringResource(R.string.admin_lic_unused),
                "used" to stringResource(R.string.admin_lic_used),
                "revoked" to stringResource(R.string.admin_lic_revoked),
            ),
            selected = filter,
            onSelect = { filter = it },
        )

        OutlinedTextField(
            value = search,
            onValueChange = { search = it },
            placeholder = { Text(stringResource(R.string.admin_search_hint)) },
            singleLine = true,
            shape = RoundedCornerShape(10.dp),
            modifier = Modifier.fillMaxWidth(),
        )

        InsetGroupedCard {
            if (filtered.isEmpty()) {
                Text(stringResource(R.string.common_empty), color = c.textTertiary, modifier = Modifier.padding(18.dp))
            } else {
                filtered.forEachIndexed { idx, lic ->
                    if (idx > 0) InsetDivider()
                    val dotColor = when (lic.status) {
                        MobileAdminLicenseStatus.UNUSED -> c.successDot
                        MobileAdminLicenseStatus.USED -> c.brand
                        MobileAdminLicenseStatus.REVOKED -> c.danger
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                Box(modifier = Modifier.size(7.dp).clip(CircleShape).background(dotColor))
                                TabularMonoText(lic.code, color = c.textPrimary, style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium))
                            }
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                TabularMonoText(
                                    text = buildString {
                                        append(if (lic.unlimitedDuration) "∞ 9999y" else "${lic.durationDays}d")
                                        append(" · ")
                                        append(if (lic.unlimitedTraffic) "∞ 9999 TB" else "${lic.quotaGb} GB")
                                        if (!lic.usedBy.isNullOrBlank()) append(" · ${lic.usedBy}")
                                    },
                                    color = c.textTertiary,
                                    style = TextStyle(fontSize = 12.sp),
                                )
                            }
                        }
                        Row {
                            IconButton(
                                onClick = {
                                    clipboard.setText(AnnotatedString(lic.code))
                                    repository.showToast(copiedToast, ToastTone.SUCCESS)
                                },
                                modifier = Modifier.size(32.dp),
                            ) {
                                Icon(Icons.Rounded.ContentCopy, contentDescription = null, tint = c.textTertiary, modifier = Modifier.size(16.dp))
                            }
                            if (lic.status == MobileAdminLicenseStatus.UNUSED) {
                                IconButton(
                                    enabled = !busy,
                                    onClick = {
                                        setBusy(true)
                                        scope.launch {
                                            repository.adminRevokeLicense(lic.code)
                                            setBusy(false)
                                        }
                                    },
                                    modifier = Modifier.size(32.dp),
                                ) {
                                    Icon(Icons.Rounded.Block, contentDescription = null, tint = c.warning, modifier = Modifier.size(16.dp))
                                }
                            }
                            if (lic.status != MobileAdminLicenseStatus.USED) {
                                IconButton(
                                    enabled = !busy,
                                    onClick = {
                                        setBusy(true)
                                        scope.launch {
                                            repository.adminDeleteLicense(lic.code)
                                            setBusy(false)
                                        }
                                    },
                                    modifier = Modifier.size(32.dp),
                                ) {
                                    Icon(Icons.Rounded.DeleteOutline, contentDescription = null, tint = c.danger, modifier = Modifier.size(16.dp))
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (genOpen) {
        var countText by remember { mutableStateOf("1") }
        var daysText by remember { mutableStateOf("30") }
        var quotaText by remember { mutableStateOf("50") }
        var infDays by remember { mutableStateOf(false) }
        var infTraffic by remember { mutableStateOf(false) }

        ModalBottomSheet(
            onDismissRequest = { genOpen = false },
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            containerColor = c.surface,
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(stringResource(R.string.admin_gen_title), color = c.textPrimary, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                OutlinedTextField(
                    value = countText,
                    onValueChange = { countText = it.filter(Char::isDigit) },
                    label = { Text(stringResource(R.string.admin_gen_count)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("7", "30", "90", "365").forEach { preset ->
                        PresetChip("${preset}d", !infDays && daysText == preset) {
                            infDays = false
                            daysText = preset
                        }
                    }
                    PresetChip(stringResource(R.string.admin_unlimited_duration), infDays) {
                        infDays = !infDays
                    }
                }
                if (!infDays) {
                    OutlinedTextField(
                        value = daysText,
                        onValueChange = { daysText = it.filter(Char::isDigit) },
                        label = { Text(stringResource(R.string.admin_gen_duration)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("50", "200", "500", "1024").forEach { preset ->
                        val lbl = if (preset == "1024") "1 TB" else "$preset GB"
                        PresetChip(lbl, !infTraffic && quotaText == preset) {
                            infTraffic = false
                            quotaText = preset
                        }
                    }
                    PresetChip(stringResource(R.string.admin_unlimited_traffic), infTraffic) {
                        infTraffic = !infTraffic
                    }
                }
                if (!infTraffic) {
                    OutlinedTextField(
                        value = quotaText,
                        onValueChange = { quotaText = it.filter(Char::isDigit) },
                        label = { Text(stringResource(R.string.admin_gen_quota)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                PrimaryActionButton(
                    text = stringResource(R.string.common_generate),
                    loading = busy,
                    enabled = !busy,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        val cnt = (countText.toIntOrNull() ?: 1).coerceIn(1, 20).toUInt()
                        val d = if (infDays) 0u else (daysText.toIntOrNull() ?: 30).coerceIn(1, 3650).toUInt()
                        val q = if (infTraffic) 0u else (quotaText.toIntOrNull() ?: 50).coerceIn(1, 102400).toUInt()
                        setBusy(true)
                        scope.launch {
                            val res = repository.adminGenerateLicenses(cnt, d, q, infDays, infTraffic)
                            setBusy(false)
                            if (res.isSuccess) genOpen = false
                        }
                    },
                )
                Spacer(Modifier.height(14.dp))
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AdminUsersPane(
    snap: MobileAdminSnapshot,
    busy: Boolean,
    repository: StannumRepository,
    setBusy: (Boolean) -> Unit,
    onInspectBehavior: (String) -> Unit,
) {
    val c = LocalStannumColors.current
    val scope = rememberCoroutineScope()
    var filter by remember { mutableStateOf("all") }
    var search by remember { mutableStateOf("") }
    var editingUser by remember { mutableStateOf<MobileAdminUserItem?>(null) }

    val isSuper = snap.operatorRole == "超级管理员"
    val filtered = remember(snap.users, filter, search) {
        val q = search.trim().lowercase()
        snap.users.filter { u ->
            val ok = when (filter) {
                "online" -> u.online
                "banned" -> u.role == "封禁"
                else -> true
            }
            val qOk = q.isEmpty() || u.username.lowercase().contains(q) || u.role.lowercase().contains(q)
            ok && qOk
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        StatusPill(
            text = "${snap.users.count { it.online }} / ${snap.users.size}",
            dotColor = c.successDot,
        )
        SlidingSegmentedControl(
            options = listOf(
                "all" to stringResource(R.string.common_all),
                "online" to stringResource(R.string.admin_user_online),
                "banned" to stringResource(R.string.admin_user_banned),
            ),
            selected = filter,
            onSelect = { filter = it },
        )
        OutlinedTextField(
            value = search,
            onValueChange = { search = it },
            placeholder = { Text(stringResource(R.string.admin_search_hint)) },
            singleLine = true,
            shape = RoundedCornerShape(10.dp),
            modifier = Modifier.fillMaxWidth(),
        )

        InsetGroupedCard {
            if (filtered.isEmpty()) {
                Text(stringResource(R.string.common_empty), color = c.textTertiary, modifier = Modifier.padding(18.dp))
            } else {
                filtered.forEachIndexed { idx, u ->
                    if (idx > 0) InsetDivider()
                    val canEdit = isSuper || (u.role != "超级管理员" && u.role != "管理员")
                    val canBan = u.username != snap.operator && u.role != "超级管理员" && (isSuper || u.role != "管理员")
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                Box(
                                    modifier = Modifier
                                        .size(7.dp)
                                        .clip(CircleShape)
                                        .background(if (u.banned) c.danger else if (u.online) c.successDot else c.textDisabled),
                                )
                                Text(u.username, color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                                RoleTagPill(u.role)
                            }
                            TabularMonoText(
                                text = buildString {
                                    if (u.online && u.virtualIp.isNotBlank()) append("${u.virtualIp} · ")
                                    append(if (u.daysRemaining > INF_DAYS) "∞" else "${u.daysRemaining}d")
                                    append(" · ")
                                    append(if (u.remainingBytes > INF_BYTES) "∞" else formatSignedBytes(u.remainingBytes))
                                    append(" · ")
                                    append(if (u.speedLimitMbs == null) "∞" else "${u.speedLimitMbs}MB/s")
                                    append(" · ${u.boundDeviceCount}/${if (u.maxDeviceCount == 0u) "∞" else u.maxDeviceCount}")
                                },
                                color = c.textTertiary,
                                style = TextStyle(fontSize = 12.sp),
                            )
                        }
                        Row {
                            IconButton(onClick = { onInspectBehavior(u.username) }, modifier = Modifier.size(32.dp)) {
                                Icon(Icons.Rounded.Timeline, contentDescription = null, tint = c.brand, modifier = Modifier.size(16.dp))
                            }
                            if (canEdit) {
                                IconButton(onClick = { editingUser = u }, modifier = Modifier.size(32.dp)) {
                                    Icon(Icons.Rounded.Edit, contentDescription = null, tint = c.textSecondary, modifier = Modifier.size(16.dp))
                                }
                            }
                            if (u.online && (isSuper || u.role != "超级管理员")) {
                                IconButton(
                                    enabled = !busy,
                                    onClick = {
                                        setBusy(true)
                                        scope.launch { repository.adminKickUser(u.username); setBusy(false) }
                                    },
                                    modifier = Modifier.size(32.dp),
                                ) {
                                    Icon(Icons.Rounded.PowerSettingsNew, contentDescription = null, tint = c.warning, modifier = Modifier.size(16.dp))
                                }
                            }
                            if (canBan) {
                                IconButton(
                                    enabled = !busy,
                                    onClick = {
                                        setBusy(true)
                                        scope.launch { repository.adminToggleUserStatus(u.username); setBusy(false) }
                                    },
                                    modifier = Modifier.size(32.dp),
                                ) {
                                    Icon(
                                        imageVector = if (u.banned) Icons.Rounded.CheckCircle else Icons.Rounded.Block,
                                        contentDescription = null,
                                        tint = if (u.banned) c.success else c.danger,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    editingUser?.let { target ->
        AdminEditUserSheet(
            user = target,
            operatorRole = snap.operatorRole,
            repository = repository,
            onDismiss = { editingUser = null },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun AdminEditUserSheet(
    user: MobileAdminUserItem,
    operatorRole: String,
    repository: StannumRepository,
    onDismiss: () -> Unit,
) {
    val c = LocalStannumColors.current
    val scope = rememberCoroutineScope()
    var subTab by remember { mutableIntStateOf(0) } // 0=basic, 1=licenses, 2=devices, 3=reset
    var detail by remember { mutableStateOf<MobileAdminUserDetail?>(null) }
    var busy by remember { mutableStateOf(false) }

    var role by remember { mutableStateOf(user.role) }
    var daysText by remember { mutableStateOf(user.daysRemaining.toString()) }
    var newPwd by remember { mutableStateOf("") }
    var speedMode by remember {
        mutableStateOf(
            when (user.speedLimitOverrideMbs) {
                null -> "default"
                0u -> "unlimited"
                else -> "custom"
            },
        )
    }
    var customSpeedText by remember { mutableStateOf((user.speedLimitOverrideMbs ?: user.roleDefaultSpeedMbs ?: 10u).toString()) }
    val isTargetSuper = user.role == "超级管理员"

    LaunchedEffect(user.username) {
        repository.adminGetUserDetail(user.username).onSuccess { detail = it }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = c.surface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 560.dp)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(user.username, color = c.textPrimary, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
            SlidingSegmentedControl(
                options = listOf(
                    0 to stringResource(R.string.admin_edit_basic),
                    1 to stringResource(R.string.admin_edit_licenses),
                    2 to stringResource(R.string.admin_edit_devices),
                    3 to stringResource(R.string.admin_edit_reset),
                ),
                selected = subTab,
                onSelect = { subTab = it },
            )

            when (subTab) {
                0 -> {
                    if (!isTargetSuper) {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            val roles = if (operatorRole == "超级管理员") {
                                listOf("管理员", "VIP", "普通用户", "封禁")
                            } else {
                                listOf("VIP", "普通用户", "封禁")
                            }
                            roles.forEach { r ->
                                PresetChip(r, role == r) { role = r }
                            }
                        }
                        OutlinedTextField(
                            value = daysText,
                            onValueChange = { daysText = it.filter { ch -> ch.isDigit() || ch == '-' } },
                            label = { Text(stringResource(R.string.admin_gen_duration)) },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    SlidingSegmentedControl(
                        options = listOf(
                            "default" to stringResource(R.string.admin_speed_default),
                            "unlimited" to stringResource(R.string.common_unlimited),
                            "custom" to stringResource(R.string.admin_speed_custom),
                        ),
                        selected = speedMode,
                        onSelect = { speedMode = it },
                    )
                    if (speedMode == "custom") {
                        OutlinedTextField(
                            value = customSpeedText,
                            onValueChange = { customSpeedText = it.filter(Char::isDigit) },
                            label = { Text("MB/s") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    OutlinedTextField(
                        value = newPwd,
                        onValueChange = { newPwd = it },
                        label = { Text(stringResource(R.string.pwd_new)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    PrimaryActionButton(
                        text = stringResource(R.string.common_save),
                        loading = busy,
                        enabled = !busy,
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            val speedOverride = when (speedMode) {
                                "unlimited" -> 0
                                "custom" -> (customSpeedText.toIntOrNull() ?: 10).coerceAtLeast(1)
                                else -> -1
                            }
                            setBusy(true)
                            scope.launch {
                                val res = repository.adminEditUser(
                                    username = user.username,
                                    role = role,
                                    daysRemaining = if (isTargetSuper) null else daysText.toIntOrNull(),
                                    newPassword = newPwd.ifBlank { null },
                                    speedLimitOverrideMbs = speedOverride,
                                )
                                setBusy(false)
                                if (res.isSuccess) onDismiss()
                            }
                        },
                    )
                }
                1 -> {
                    val list = detail?.licenses ?: emptyList()
                    if (list.isEmpty()) {
                        Text(stringResource(R.string.common_empty), color = c.textTertiary, modifier = Modifier.padding(12.dp))
                    } else {
                        InsetGroupedCard {
                            list.forEachIndexed { idx, lic ->
                                if (idx > 0) InsetDivider()
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        TabularMonoText(lic.code, color = c.textPrimary, style = TextStyle(fontSize = 12.sp))
                                        TabularMonoText(
                                            "${if (lic.unlimitedDuration) "9999y" else "${lic.durationDays}d"} · ${if (lic.unlimitedTraffic) "9999 TB" else "${lic.quotaGb} GB"}",
                                            color = c.textTertiary,
                                            style = TextStyle(fontSize = 12.sp),
                                        )
                                    }
                                    if (lic.status == MobileAdminLicenseStatus.USED && !isTargetSuper) {
                                        TextButton(
                                            enabled = !busy,
                                            onClick = {
                                                setBusy(true)
                                                scope.launch {
                                                    repository.adminRevokeUserLicense(user.username, lic.code)
                                                    repository.adminGetUserDetail(user.username).onSuccess { detail = it }
                                                    setBusy(false)
                                                }
                                            },
                                        ) {
                                            Text(stringResource(R.string.admin_revoke_btn), color = c.danger, fontSize = 12.sp)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                2 -> {
                    val list = detail?.devices ?: emptyList()
                    if (list.isEmpty()) {
                        Text(stringResource(R.string.common_empty), color = c.textTertiary, modifier = Modifier.padding(12.dp))
                    } else {
                        InsetGroupedCard {
                            list.forEachIndexed { idx, dev ->
                                if (idx > 0) InsetDivider()
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(dev.deviceName, color = c.textPrimary, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                                        TabularMonoText(
                                            "${dev.loginIp.ifBlank { "-" }} · ${dev.deviceHash.take(12)}",
                                            color = c.textTertiary,
                                            style = TextStyle(fontSize = 12.sp),
                                        )
                                    }
                                    Row {
                                        IconButton(
                                            enabled = !busy,
                                            onClick = {
                                                setBusy(true)
                                                scope.launch {
                                                    repository.adminToggleUserDeviceBan(user.username, dev.deviceHash)
                                                    repository.adminGetUserDetail(user.username).onSuccess { detail = it }
                                                    setBusy(false)
                                                }
                                            },
                                            modifier = Modifier.size(32.dp),
                                        ) {
                                            Icon(
                                                imageVector = if (dev.isBanned) Icons.Rounded.CheckCircle else Icons.Rounded.Block,
                                                contentDescription = null,
                                                tint = if (dev.isBanned) c.success else c.warning,
                                                modifier = Modifier.size(16.dp),
                                            )
                                        }
                                        IconButton(
                                            enabled = !busy,
                                            onClick = {
                                                setBusy(true)
                                                scope.launch {
                                                    repository.adminRemoveUserDevice(user.username, dev.deviceHash)
                                                    repository.adminGetUserDetail(user.username).onSuccess { detail = it }
                                                    setBusy(false)
                                                }
                                            },
                                            modifier = Modifier.size(32.dp),
                                        ) {
                                            Icon(Icons.Rounded.DeleteOutline, contentDescription = null, tint = c.danger, modifier = Modifier.size(16.dp))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                else -> {
                    InsetGroupedCard {
                        ResetRow(
                            label = stringResource(R.string.admin_reset_traffic),
                            enabled = !busy,
                            onReset = {
                                setBusy(true)
                                scope.launch {
                                    repository.adminResetUser(user.username, true, false, false)
                                    setBusy(false)
                                }
                            },
                        )
                        InsetDivider()
                        ResetRow(
                            label = stringResource(R.string.admin_reset_duration),
                            enabled = !busy,
                            onReset = {
                                setBusy(true)
                                scope.launch {
                                    repository.adminResetUser(user.username, false, true, false)
                                    setBusy(false)
                                }
                            },
                        )
                        InsetDivider()
                        ResetRow(
                            label = stringResource(R.string.admin_reset_devices),
                            enabled = !busy,
                            onReset = {
                                setBusy(true)
                                scope.launch {
                                    repository.adminResetUser(user.username, false, false, true)
                                    setBusy(false)
                                }
                            },
                        )
                    }
                }
            }
            Spacer(Modifier.height(14.dp))
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun AdminSystemPane(
    snap: MobileAdminSnapshot,
    analytics: MobileTrafficAnalytics?,
    trafficRange: String,
    refreshSec: Int,
    busy: Boolean,
    repository: StannumRepository,
    onRangeChange: (String) -> Unit,
    onRefreshSecChange: (Int) -> Unit,
    setBusy: (Boolean) -> Unit,
) {
    val c = LocalStannumColors.current
    val scope = rememberCoroutineScope()
    var dnsOpen by remember { mutableStateOf(false) }
    val sys = snap.system

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        // Auto-Refresh Selector
        SlidingSegmentedControl(
            options = listOf(
                3 to "3s",
                5 to "5s",
                10 to "10s",
                0 to stringResource(R.string.admin_auto_refresh_off),
            ),
            selected = refreshSec,
            onSelect = onRefreshSecChange,
        )

        // KPI Trio
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            KpiCard(stringResource(R.string.admin_sys_tunnels), sys.onlineTunnels.toString(), Modifier.weight(1f))
            KpiCard(stringResource(R.string.admin_sys_users), snap.users.size.toString(), Modifier.weight(1f))
            KpiCard(
                stringResource(R.string.admin_sys_licenses),
                snap.licenses.count { it.status == MobileAdminLicenseStatus.UNUSED }.toString(),
                Modifier.weight(1f),
            )
        }

        // System Probe Metrics Card
        InsetGroupedCard {
            AdminKvRow(stringResource(R.string.label_server), sys.gatewayHost)
            InsetDivider()
            AdminKvRow(stringResource(R.string.label_protocol), sys.protocol)
            InsetDivider()
            AdminKvRow(stringResource(R.string.admin_sys_uptime), formatDuration(sys.uptimeSecs))
            InsetDivider()
            AdminKvRow(stringResource(R.string.admin_sys_cpu), "${"%.1f".format(sys.cpuUsagePct)}%")
            InsetDivider()
            AdminKvRow(stringResource(R.string.admin_sys_ram), "${sys.memoryUsedMb} / ${sys.memoryTotalMb} MB")
            InsetDivider()
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { dnsOpen = true }
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(stringResource(R.string.admin_sys_dns), color = c.textSecondary, fontSize = 13.5.sp)
                TabularMonoText(
                    text = sys.dnsServers.joinToString(", ").ifBlank { "—" },
                    color = c.brand,
                    style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium),
                )
            }
        }

        // Traffic Trend Line Chart Card
        InsetGroupedCard {
            Column(
                modifier = Modifier.fillMaxWidth().padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(stringResource(R.string.admin_sys_traffic_trend), color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("1m", "15m", "1h", "24h", "7d", "30d", "1y").forEach { r ->
                        PresetChip(r, trafficRange == r) { onRangeChange(r) }
                    }
                }
                TrafficLineChart(
                    analytics = analytics,
                    modifier = Modifier.fillMaxWidth().height(150.dp),
                )
                if (analytics != null && analytics.topClients.isNotEmpty()) {
                    HorizontalDivider(thickness = 0.5.dp, color = c.rowDivider)
                    Text(stringResource(R.string.admin_sys_top_clients), color = c.textSecondary, fontSize = 12.sp, fontWeight = FontWeight.Medium)
                    analytics.topClients.take(5).forEach { client ->
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                Text(client.username, color = c.textPrimary, fontSize = 12.5.sp)
                                TabularMonoText(
                                    "${formatSignedBytes(client.totalBytes.toLong())} · ${"%.1f".format(client.sharePct)}%",
                                    color = c.textTertiary,
                                    style = TextStyle(fontSize = 12.sp),
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(5.dp)
                                    .clip(CircleShape)
                                    .background(c.subtle),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth((client.sharePct / 100.0).toFloat().coerceIn(0.02f, 1f))
                                        .height(5.dp)
                                        .clip(CircleShape)
                                        .background(c.brand),
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    if (dnsOpen) {
        var draft by remember { mutableStateOf("") }
        var items by remember { mutableStateOf(sys.dnsServers) }
        ModalBottomSheet(
            onDismissRequest = { dnsOpen = false },
            containerColor = c.surface,
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(stringResource(R.string.admin_sys_dns), color = c.textPrimary, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(
                        value = draft,
                        onValueChange = { draft = it },
                        placeholder = { Text("1.1.1.1") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedButton(
                        enabled = items.size < 4,
                        onClick = {
                            val ip = draft.trim()
                            if (ip.isNotEmpty() && ip !in items) {
                                items = items + ip
                                draft = ""
                            }
                        },
                    ) {
                        Text(stringResource(R.string.common_add))
                    }
                }
                InsetGroupedCard {
                    items.forEachIndexed { idx, ip ->
                        if (idx > 0) InsetDivider()
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            TabularMonoText(ip, color = c.textPrimary, style = TextStyle(fontSize = 13.sp))
                            IconButton(
                                onClick = { items = items.filterIndexed { i, _ -> i != idx } },
                                modifier = Modifier.size(30.dp),
                            ) {
                                Icon(Icons.Rounded.DeleteOutline, contentDescription = null, tint = c.danger, modifier = Modifier.size(16.dp))
                            }
                        }
                    }
                }
                PrimaryActionButton(
                    text = stringResource(R.string.common_save),
                    loading = busy,
                    enabled = !busy && items.isNotEmpty(),
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        setBusy(true)
                        scope.launch {
                            val res = repository.adminUpdateDns(items)
                            setBusy(false)
                            if (res.isSuccess) dnsOpen = false
                        }
                    },
                )
                Spacer(Modifier.height(14.dp))
            }
        }
    }
}

@Composable
private fun TrafficLineChart(
    analytics: MobileTrafficAnalytics?,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    val points = analytics?.points ?: emptyList()
    if (points.isEmpty()) {
        Box(modifier = modifier, contentAlignment = Alignment.Center) {
            Text(stringResource(R.string.common_empty), color = c.textTertiary, fontSize = 12.5.sp)
        }
        return
    }
    Canvas(modifier = modifier) {
        val maxVal = points.maxOf { maxOf(it.rxBytes, it.txBytes) }.coerceAtLeast(1uL).toFloat()
        val rxColor = c.successDot
        val txColor = c.brand
        val gridColor = c.rowDivider

        for (i in 0..3) {
            val y = size.height * (i / 3f)
            drawLine(gridColor, Offset(0f, y), Offset(size.width, y), strokeWidth = 1f)
        }

        val stepX = if (points.size > 1) size.width / (points.size - 1) else size.width
        val rxPath = Path()
        val txPath = Path()
        points.forEachIndexed { i, pt ->
            val x = stepX * i
            val rxY = size.height - (pt.rxBytes.toFloat() / maxVal) * (size.height - 8f) - 4f
            val txY = size.height - (pt.txBytes.toFloat() / maxVal) * (size.height - 8f) - 4f
            if (i == 0) {
                rxPath.moveTo(x, rxY)
                txPath.moveTo(x, txY)
            } else {
                rxPath.lineTo(x, rxY)
                txPath.lineTo(x, txY)
            }
        }
        drawPath(rxPath, color = rxColor, style = Stroke(width = 4f, cap = StrokeCap.Round))
        drawPath(txPath, color = txColor, style = Stroke(width = 4f, cap = StrokeCap.Round))
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AdminBehaviorPane(
    snap: MobileAdminSnapshot,
    selectedUser: String,
    refreshTick: Int,
    repository: StannumRepository,
    onUserChange: (String) -> Unit,
) {
    val c = LocalStannumColors.current
    var range by remember { mutableStateOf("1h") }
    var search by remember { mutableStateOf("") }
    var userMenuOpen by remember { mutableStateOf(false) }
    var data by remember { mutableStateOf<MobileBehaviorAuditResponse?>(null) }

    LaunchedEffect(selectedUser, range, search, refreshTick) {
        repository.adminGetBehaviorAudit(
            username = selectedUser.takeIf { it != "all" },
            range = range,
            query = search.ifBlank { null },
        ).onSuccess { data = it }
    }

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        val resp = data
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            KpiCard(stringResource(R.string.admin_behavior_clients), (resp?.clients?.size ?: 0).toString(), Modifier.weight(1f))
            KpiCard(
                stringResource(R.string.admin_behavior_traffic),
                formatSignedBytes(((resp?.totalRxBytes ?: 0uL) + (resp?.totalTxBytes ?: 0uL)).toLong()),
                Modifier.weight(1f),
            )
            KpiCard(stringResource(R.string.admin_behavior_cpu), "${"%.1f".format(resp?.avgCpuPct ?: 0.0)}%", Modifier.weight(1f))
            KpiCard(stringResource(R.string.admin_behavior_mem), "${resp?.avgMemMb ?: 0}M", Modifier.weight(1f))
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box {
                OutlinedButton(onClick = { userMenuOpen = true }, shape = RoundedCornerShape(8.dp)) {
                    Text(if (selectedUser == "all") stringResource(R.string.common_all) else selectedUser, fontSize = 12.sp)
                }
                DropdownMenu(expanded = userMenuOpen, onDismissRequest = { userMenuOpen = false }) {
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.common_all)) },
                        onClick = { userMenuOpen = false; onUserChange("all") },
                    )
                    snap.users.forEach { u ->
                        DropdownMenuItem(
                            text = { Text(u.username) },
                            onClick = { userMenuOpen = false; onUserChange(u.username) },
                        )
                    }
                }
            }
            OutlinedTextField(
                value = search,
                onValueChange = { search = it },
                placeholder = { Text(stringResource(R.string.admin_search_hint)) },
                singleLine = true,
                shape = RoundedCornerShape(10.dp),
                modifier = Modifier.weight(1f),
            )
        }

        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("5m", "1h", "24h", "7d", "30d").forEach { r ->
                PresetChip(r, range == r) { range = r }
            }
        }

        val records = resp?.records ?: emptyList()
        val maxTraffic = (records.maxOfOrNull { it.rxBytes + it.txBytes } ?: 1uL).coerceAtLeast(1uL).toFloat()
        InsetGroupedCard {
            if (records.isEmpty()) {
                Text(stringResource(R.string.common_empty), color = c.textTertiary, modifier = Modifier.padding(18.dp))
            } else {
                records.take(100).forEachIndexed { idx, row ->
                    if (idx > 0) InsetDivider()
                    val trafficRatio = ((row.rxBytes + row.txBytes).toFloat() / maxTraffic).coerceIn(0f, 1f)
                    val cpuRatio = (row.cpuPct / 100.0).toFloat().coerceIn(0f, 1f)
                    Column(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            Text(
                                text = "${row.appName} ${if (row.pid > 0u) "(${row.pid})" else ""}",
                                color = c.textPrimary,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            TabularMonoText(row.timeText.substringAfter(' '), color = c.textTertiary, style = TextStyle(fontSize = 12.sp))
                        }
                        TabularMonoText(
                            text = "${row.username} · ${row.protocol} · ${row.srcIp} → ${row.dstIp}",
                            color = c.textSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            style = TextStyle(fontSize = 12.sp),
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            HeatTag("↑${formatSignedBytes(row.txBytes.toLong())} ↓${formatSignedBytes(row.rxBytes.toLong())}", Color(0xFF10B981), trafficRatio)
                            HeatTag("CPU ${"%.1f".format(row.cpuPct)}%", Color(0xFFF59E0B), cpuRatio)
                            if (row.memMb > 0u) HeatTag("${row.memMb} MB", Color(0xFF3B82F6), (row.memMb.toFloat() / 4096f).coerceIn(0f, 1f))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun AdminAuditLogsPane(snap: MobileAdminSnapshot) {
    val c = LocalStannumColors.current
    InsetGroupedCard {
        if (snap.auditLogs.isEmpty()) {
            Text(stringResource(R.string.common_empty), color = c.textTertiary, modifier = Modifier.padding(18.dp))
        } else {
            snap.auditLogs.forEachIndexed { idx, entry ->
                if (idx > 0) InsetDivider()
                Column(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text("${entry.operator} · ${entry.action}", color = c.textPrimary, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                        TabularMonoText(entry.time, color = c.textTertiary, style = TextStyle(fontSize = 12.sp))
                    }
                    Text("${entry.target} — ${entry.detail}", color = c.textSecondary, fontSize = 12.sp)
                }
            }
        }
    }
}

@Composable
private fun KpiCard(label: String, value: String, modifier: Modifier = Modifier) {
    val c = LocalStannumColors.current
    InsetGroupedCard(modifier = modifier) {
        Column(
            modifier = Modifier.padding(10.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(label, color = c.textTertiary, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            TabularMonoText(
                text = value,
                color = c.textPrimary,
                style = TextStyle(fontSize = 16.sp, fontWeight = FontWeight.SemiBold),
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun AdminKvRow(label: String, value: String) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = c.textSecondary, fontSize = 13.5.sp)
        TabularMonoText(value, color = c.textPrimary, style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium))
    }
}

@Composable
private fun PresetChip(label: String, active: Boolean, onClick: () -> Unit) {
    val c = LocalStannumColors.current
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(8.dp))
            .background(if (active) c.brandSoft else c.subtle)
            .border(0.5.dp, if (active) c.brand else c.borderSubtle, RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 5.dp),
    ) {
        Text(
            text = label,
            color = if (active) c.brand else c.textSecondary,
            fontSize = 12.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
        )
    }
}

@Composable
private fun HeatTag(text: String, tint: Color, ratio: Float) {
    val alpha = 0.08f + ratio * 0.24f
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(tint.copy(alpha = alpha))
            .padding(horizontal = 6.dp, vertical = 2.dp),
    ) {
        TabularMonoText(text, color = LocalStannumColors.current.textPrimary, style = TextStyle(fontSize = 12.sp))
    }
}

@Composable
private fun ResetRow(label: String, enabled: Boolean, onReset: () -> Unit) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = c.textPrimary, fontSize = 13.5.sp)
        TextButton(enabled = enabled, onClick = onReset) {
            Text(stringResource(R.string.admin_reset_btn), color = c.warning, fontWeight = FontWeight.Medium)
        }
    }
}
