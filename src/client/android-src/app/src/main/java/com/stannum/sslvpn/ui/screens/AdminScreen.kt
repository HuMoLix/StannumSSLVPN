package com.stannum.sslvpn.ui.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Block
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.People
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.ShowChart
import androidx.compose.material.icons.outlined.Storage
import androidx.compose.material.icons.outlined.VpnKey
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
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
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.DesktopIconButton
import com.stannum.sslvpn.ui.components.DesktopLinkButton
import com.stannum.sslvpn.ui.components.DesktopPrimaryButton
import com.stannum.sslvpn.ui.components.DesktopSecondaryButton
import com.stannum.sslvpn.ui.components.GroupSectionLabel
import com.stannum.sslvpn.ui.components.IconHoverTone
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.RoleTagPill
import com.stannum.sslvpn.ui.components.SlidingSegmentedControl
import com.stannum.sslvpn.ui.components.StannumCard
import com.stannum.sslvpn.ui.components.StannumDialog
import com.stannum.sslvpn.ui.components.StannumMetaPill
import com.stannum.sslvpn.ui.components.StannumTagMuted
import com.stannum.sslvpn.ui.components.StannumTextField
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
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private const val INF_DAYS = 1000 * 365
private const val INF_BYTES = 1000L * 1024L * 1024L * 1024L * 1024L
private val CHART_RX_BLUE = Color(0xFF3B82F6)
private val CHART_TX_GREEN = Color(0xFF10B981)
private val CHART_AMBER = Color(0xFFF59E0B)

private data class AdminNavSpec(
    val index: Int,
    val labelRes: Int,
    val icon: ImageVector,
)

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

    val navItems = remember {
        listOf(
            AdminNavSpec(0, R.string.admin_tab_licenses, Icons.Outlined.VpnKey),
            AdminNavSpec(1, R.string.admin_tab_users, Icons.Outlined.People),
            AdminNavSpec(2, R.string.admin_tab_system, Icons.Outlined.Storage),
            AdminNavSpec(3, R.string.admin_tab_behavior, Icons.Outlined.ShowChart),
            AdminNavSpec(4, R.string.admin_tab_audit, Icons.Outlined.Description),
        )
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas),
    ) {
        // Clean Google-style Header + Tonal Pill Tab Bar
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(c.canvas)
                .statusBarsPadding(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    DesktopIconButton(
                        icon = Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = null,
                        tint = c.textPrimary,
                        size = 36.dp,
                        iconSize = 20.dp,
                        onClick = onBack,
                    )
                    Text(
                        text = stringResource(R.string.admin_title),
                        color = c.textPrimary,
                        fontSize = 20.sp,
                        fontWeight = FontWeight.SemiBold,
                        letterSpacing = (-0.4).sp,
                    )
                }
                DesktopIconButton(
                    icon = Icons.Outlined.Refresh,
                    contentDescription = null,
                    tint = c.textSecondary,
                    size = 34.dp,
                    iconSize = 18.dp,
                    onClick = { scope.launch { reload(false) } },
                )
            }

            // Horizontal Tonal Pill Tabs (Google Material 3 Expressive)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(start = 16.dp, end = 16.dp, bottom = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                navItems.forEach { item ->
                    val active = activeTab == item.index
                    Row(
                        modifier = Modifier
                            .height(36.dp)
                            .clip(CircleShape)
                            .background(if (active) c.brandSoft else c.surface)
                            .border(
                                width = if (active) 0.dp else 1.dp,
                                color = if (active) Color.Transparent else c.borderSubtle,
                                shape = CircleShape,
                            )
                            .clickable { activeTab = item.index }
                            .padding(horizontal = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Icon(
                            imageVector = item.icon,
                            contentDescription = null,
                            tint = if (active) c.brand else c.textSecondary,
                            modifier = Modifier.size(16.dp),
                        )
                        Text(
                            text = stringResource(item.labelRes),
                            color = if (active) c.brand else c.textSecondary,
                            fontSize = 13.sp,
                            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                            maxLines = 1,
                        )
                    }
                }
            }
            HorizontalDivider(thickness = 0.5.dp, color = c.borderSubtle)
        }

        // Pane Body
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 14.dp),
        ) {
            val snap = adminSnap
            when {
                loading && snap == null -> {
                    Box(modifier = Modifier.fillMaxWidth().padding(48.dp), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.dp, color = c.brand)
                    }
                }
                errorMsg.isNotBlank() && snap == null -> {
                    Text(errorMsg, color = c.danger, fontSize = 13.sp)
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

@OptIn(ExperimentalLayoutApi::class, ExperimentalFoundationApi::class)
@Composable
private fun AdminLicensesPane(
    snap: MobileAdminSnapshot,
    busy: Boolean,
    repository: StannumRepository,
    setBusy: (Boolean) -> Unit,
) {
    val c = LocalStannumColors.current
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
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
        // .admin-pane-header
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.admin_tab_licenses),
                color = c.textPrimary,
                fontSize = 20.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.4).sp,
            )
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                StannumMetaPill(
                    text = "${snap.licenses.count { it.status == MobileAdminLicenseStatus.UNUSED }} / ${snap.licenses.size}",
                )
                DesktopPrimaryButton(
                    text = stringResource(R.string.common_generate),
                    compact = true,
                    height = 26.dp,
                    icon = Icons.Outlined.Add,
                    onClick = { genOpen = true },
                )
            }
        }

        // .admin-filter-row
        SlidingSegmentedControl(
            options = listOf(
                "all" to stringResource(R.string.common_all),
                "unused" to stringResource(R.string.admin_lic_unused),
                "used" to stringResource(R.string.admin_lic_used),
                "revoked" to stringResource(R.string.admin_lic_revoked),
            ),
            selected = filter,
            onSelect = { filter = it },
            compact = true,
            modifier = Modifier.fillMaxWidth(),
        )
        StannumTextField(
            value = search,
            onValueChange = { search = it },
            placeholder = stringResource(R.string.admin_search_hint),
            compact = true,
            leadingIcon = Icons.Outlined.Search,
        )

        StannumCard {
            if (filtered.isEmpty()) {
                Text(
                    text = stringResource(R.string.common_empty),
                    color = c.textTertiary,
                    fontSize = 12.5.sp,
                    modifier = Modifier.padding(20.dp),
                )
            } else {
                filtered.forEachIndexed { idx, lic ->
                    if (idx > 0) InsetDivider()
                    val (dotColor, haloColor) = when (lic.status) {
                        MobileAdminLicenseStatus.UNUSED -> c.successDot to c.successHalo
                        MobileAdminLicenseStatus.USED -> c.textDisabled to Color.Transparent
                        MobileAdminLicenseStatus.REVOKED -> c.danger to c.dangerBg
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .combinedClickable(
                                    onClick = {},
                                    onLongClick = {
                                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                        clipboard.setText(AnnotatedString(lic.code))
                                        repository.showToast(copiedToast, ToastTone.SUCCESS)
                                    },
                                )
                                .padding(end = 8.dp),
                            verticalArrangement = Arrangement.spacedBy(3.dp),
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(14.dp)
                                        .clip(CircleShape)
                                        .background(haloColor),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(8.dp)
                                            .clip(CircleShape)
                                            .background(dotColor),
                                    )
                                }
                                TabularMonoText(
                                    text = lic.code,
                                    color = c.textPrimary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium),
                                )
                            }
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                                modifier = Modifier.padding(start = 22.dp),
                            ) {
                                if (lic.unlimitedDuration) {
                                    Icon(
                                        painter = painterResource(R.drawable.ic_sn_infinity),
                                        contentDescription = stringResource(R.string.common_unlimited),
                                        tint = c.textTertiary,
                                        modifier = Modifier.size(15.dp),
                                    )
                                } else {
                                    TabularMonoText("${lic.durationDays}d", color = c.textTertiary, style = TextStyle(fontSize = 11.5.sp))
                                }
                                Text("·", color = c.textTertiary, fontSize = 11.5.sp)
                                if (lic.unlimitedTraffic) {
                                    Icon(
                                        painter = painterResource(R.drawable.ic_sn_infinity),
                                        contentDescription = stringResource(R.string.common_unlimited),
                                        tint = c.textTertiary,
                                        modifier = Modifier.size(15.dp),
                                    )
                                } else {
                                    TabularMonoText("${lic.quotaGb} GB", color = c.textTertiary, style = TextStyle(fontSize = 11.5.sp))
                                }
                                if (!lic.usedBy.isNullOrBlank()) {
                                    Text("· ${lic.usedBy}", color = c.textTertiary, fontSize = 11.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                }
                            }
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                            if (lic.status == MobileAdminLicenseStatus.UNUSED) {
                                DesktopIconButton(
                                    icon = Icons.Outlined.Block,
                                    contentDescription = null,
                                    tint = c.warning,
                                    hoverTone = IconHoverTone.WARNING,
                                    enabled = !busy,
                                    onClick = {
                                        setBusy(true)
                                        scope.launch {
                                            repository.adminRevokeLicense(lic.code)
                                            setBusy(false)
                                        }
                                    },
                                )
                            }
                            if (lic.status != MobileAdminLicenseStatus.USED) {
                                DesktopIconButton(
                                    icon = Icons.Outlined.Delete,
                                    contentDescription = null,
                                    tint = c.danger,
                                    hoverTone = IconHoverTone.DANGER,
                                    enabled = !busy,
                                    onClick = {
                                        setBusy(true)
                                        scope.launch {
                                            repository.adminDeleteLicense(lic.code)
                                            setBusy(false)
                                        }
                                    },
                                )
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

        StannumDialog(
            title = stringResource(R.string.admin_gen_title),
            dismissible = !busy,
            onDismiss = { genOpen = false },
            footer = {
                DesktopSecondaryButton(
                    text = stringResource(R.string.common_cancel),
                    enabled = !busy,
                    compact = true,
                    onClick = { genOpen = false },
                )
                DesktopPrimaryButton(
                    text = stringResource(R.string.common_generate),
                    loading = busy,
                    enabled = !busy,
                    compact = true,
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
            },
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(stringResource(R.string.admin_gen_count), color = c.textSecondary, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        listOf("1", "5", "10").forEach { preset ->
                            PresetChip(preset, countText == preset) { countText = preset }
                        }
                    }
                }
                StannumTextField(
                    value = countText,
                    onValueChange = { countText = it.filter(Char::isDigit) },
                    compact = true,
                    mono = true,
                )
            }
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(stringResource(R.string.admin_gen_duration), color = c.textSecondary, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf("7", "30", "90", "365").forEach { preset ->
                        PresetChip("${preset}d", !infDays && daysText == preset) {
                            infDays = false
                            daysText = preset
                        }
                    }
                    PresetChip(stringResource(R.string.admin_unlimited_duration), infDays) { infDays = !infDays }
                }
                if (infDays) {
                    ReadonlyUnlimitedPill("9999 Years")
                } else {
                    StannumTextField(
                        value = daysText,
                        onValueChange = { daysText = it.filter(Char::isDigit) },
                        compact = true,
                        mono = true,
                    )
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(stringResource(R.string.admin_gen_quota), color = c.textSecondary, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf("50", "200", "500", "1024").forEach { preset ->
                        val lbl = if (preset == "1024") "1 TB" else "$preset GB"
                        PresetChip(lbl, !infTraffic && quotaText == preset) {
                            infTraffic = false
                            quotaText = preset
                        }
                    }
                    PresetChip(stringResource(R.string.admin_unlimited_traffic), infTraffic) { infTraffic = !infTraffic }
                }
                if (infTraffic) {
                    ReadonlyUnlimitedPill("9999 TB")
                } else {
                    StannumTextField(
                        value = quotaText,
                        onValueChange = { quotaText = it.filter(Char::isDigit) },
                        compact = true,
                        mono = true,
                    )
                }
            }
        }
    }
}

@Composable
private fun ReadonlyUnlimitedPill(label: String) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(34.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(c.canvas)
            .border(1.dp, c.borderSubtle, RoundedCornerShape(10.dp))
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(
            painter = painterResource(R.drawable.ic_sn_infinity),
            contentDescription = stringResource(R.string.common_unlimited),
            tint = c.textSecondary,
            modifier = Modifier.size(17.dp),
        )
        TabularMonoText(label, color = c.textSecondary, style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium))
    }
}

@OptIn(ExperimentalLayoutApi::class)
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
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.admin_tab_users),
                color = c.textPrimary,
                fontSize = 20.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.4).sp,
            )
            StannumMetaPill(
                text = "${snap.users.count { it.online }} / ${snap.users.size}",
                dotColor = c.successDot,
            )
        }
        SlidingSegmentedControl(
            options = listOf(
                "all" to stringResource(R.string.common_all),
                "online" to stringResource(R.string.admin_user_online),
                "banned" to stringResource(R.string.admin_user_banned),
            ),
            selected = filter,
            onSelect = { filter = it },
            compact = true,
            modifier = Modifier.fillMaxWidth(),
        )
        StannumTextField(
            value = search,
            onValueChange = { search = it },
            placeholder = stringResource(R.string.admin_search_hint),
            compact = true,
            leadingIcon = Icons.Outlined.Search,
        )

        StannumCard {
            if (filtered.isEmpty()) {
                Text(
                    text = stringResource(R.string.common_empty),
                    color = c.textTertiary,
                    fontSize = 12.5.sp,
                    modifier = Modifier.padding(20.dp),
                )
            } else {
                filtered.forEachIndexed { idx, u ->
                    if (idx > 0) InsetDivider()
                    val canEdit = isSuper || (u.role != "超级管理员" && u.role != "管理员")
                    val canBan = u.username != snap.operator && u.role != "超级管理员" && (isSuper || u.role != "管理员")
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(
                            modifier = Modifier.weight(1f).padding(end = 6.dp),
                            verticalArrangement = Arrangement.spacedBy(3.dp),
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(7.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(7.dp)
                                        .clip(CircleShape)
                                        .background(if (u.banned) c.danger else if (u.online) c.successDot else c.textDisabled),
                                )
                                Text(
                                    text = u.username,
                                    color = c.textPrimary,
                                    fontSize = 13.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                RoleTagPill(u.role)
                            }
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(3.dp),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                val metaStyle = TextStyle(fontSize = 11.5.sp)
                                val centerMod = Modifier.align(Alignment.CenterVertically)
                                if (u.online && u.virtualIp.isNotBlank()) {
                                    TabularMonoText("${u.virtualIp} ·", color = c.textTertiary, style = metaStyle, modifier = centerMod)
                                }
                                if (u.daysRemaining > INF_DAYS) {
                                    Icon(
                                        painter = painterResource(R.drawable.ic_sn_infinity),
                                        contentDescription = stringResource(R.string.common_unlimited),
                                        tint = c.textTertiary,
                                        modifier = centerMod.size(14.dp),
                                    )
                                } else {
                                    TabularMonoText("${u.daysRemaining}d", color = c.textTertiary, style = metaStyle, modifier = centerMod)
                                }
                                TabularMonoText("·", color = c.textTertiary, style = metaStyle, modifier = centerMod)
                                if (u.remainingBytes > INF_BYTES) {
                                    Icon(
                                        painter = painterResource(R.drawable.ic_sn_infinity),
                                        contentDescription = stringResource(R.string.common_unlimited),
                                        tint = c.textTertiary,
                                        modifier = centerMod.size(14.dp),
                                    )
                                } else {
                                    TabularMonoText(formatSignedBytes(u.remainingBytes), color = c.textTertiary, style = metaStyle, modifier = centerMod)
                                }
                                TabularMonoText("·", color = c.textTertiary, style = metaStyle, modifier = centerMod)
                                if (u.speedLimitMbs == null) {
                                    Icon(
                                        painter = painterResource(R.drawable.ic_sn_infinity),
                                        contentDescription = stringResource(R.string.common_unlimited),
                                        tint = c.textTertiary,
                                        modifier = centerMod.size(14.dp),
                                    )
                                } else {
                                    TabularMonoText("${u.speedLimitMbs}MB/s", color = c.textTertiary, style = metaStyle, modifier = centerMod)
                                }
                                TabularMonoText("· ${u.boundDeviceCount}/", color = c.textTertiary, style = metaStyle, modifier = centerMod)
                                if (u.maxDeviceCount == 0u) {
                                    Icon(
                                        painter = painterResource(R.drawable.ic_sn_infinity),
                                        contentDescription = stringResource(R.string.common_unlimited),
                                        tint = c.textTertiary,
                                        modifier = centerMod.size(14.dp),
                                    )
                                } else {
                                    TabularMonoText(u.maxDeviceCount.toString(), color = c.textTertiary, style = metaStyle, modifier = centerMod)
                                }
                            }
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                            DesktopIconButton(
                                icon = Icons.Outlined.ShowChart,
                                contentDescription = null,
                                tint = c.brand,
                                onClick = { onInspectBehavior(u.username) },
                            )
                            if (canEdit) {
                                DesktopIconButton(
                                    icon = Icons.Outlined.Edit,
                                    contentDescription = null,
                                    tint = c.textSecondary,
                                    enabled = !busy,
                                    onClick = { editingUser = u },
                                )
                            }
                            if (u.online && (isSuper || u.role != "超级管理员")) {
                                DesktopIconButton(
                                    painter = painterResource(R.drawable.ic_sn_power),
                                    contentDescription = null,
                                    tint = c.warning,
                                    hoverTone = IconHoverTone.WARNING,
                                    enabled = !busy,
                                    onClick = {
                                        setBusy(true)
                                        scope.launch { repository.adminKickUser(u.username); setBusy(false) }
                                    },
                                )
                            }
                            if (canBan) {
                                DesktopIconButton(
                                    icon = if (u.banned) Icons.Outlined.CheckCircle else Icons.Outlined.Block,
                                    contentDescription = null,
                                    tint = if (u.banned) c.success else c.danger,
                                    hoverTone = if (u.banned) IconHoverTone.SUCCESS else IconHoverTone.DANGER,
                                    enabled = !busy,
                                    onClick = {
                                        setBusy(true)
                                        scope.launch { repository.adminToggleUserStatus(u.username); setBusy(false) }
                                    },
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    editingUser?.let { target ->
        AdminEditUserDialog(
            user = target,
            operatorRole = snap.operatorRole,
            repository = repository,
            onDismiss = { editingUser = null },
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AdminEditUserDialog(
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

    StannumDialog(
        title = user.username,
        dismissible = !busy,
        onDismiss = onDismiss,
        maxWidth = 480.dp,
        footer = {
            DesktopSecondaryButton(
                text = stringResource(R.string.common_close),
                enabled = !busy,
                compact = true,
                onClick = onDismiss,
            )
            if (subTab == 0) {
                DesktopPrimaryButton(
                    text = stringResource(R.string.common_save),
                    loading = busy,
                    enabled = !busy,
                    compact = true,
                    onClick = {
                        val speedOverride = when (speedMode) {
                            "unlimited" -> 0
                            "custom" -> (customSpeedText.toIntOrNull() ?: 10).coerceAtLeast(1)
                            else -> -1
                        }
                        busy = true
                        scope.launch {
                            val res = repository.adminEditUser(
                                username = user.username,
                                role = role,
                                daysRemaining = if (isTargetSuper) null else daysText.toIntOrNull(),
                                newPassword = newPwd.ifBlank { null },
                                speedLimitOverrideMbs = speedOverride,
                            )
                            busy = false
                            if (res.isSuccess) onDismiss()
                        }
                    },
                )
            }
        },
    ) {
        SlidingSegmentedControl(
            options = listOf(
                0 to stringResource(R.string.admin_edit_basic),
                1 to stringResource(R.string.admin_edit_licenses),
                2 to stringResource(R.string.admin_edit_devices),
                3 to stringResource(R.string.admin_edit_reset),
            ),
            selected = subTab,
            onSelect = { subTab = it },
            compact = true,
            modifier = Modifier.fillMaxWidth(),
        )

        when (subTab) {
            0 -> {
                if (!isTargetSuper) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                        val roles = if (operatorRole == "超级管理员") {
                            listOf("管理员", "VIP", "普通用户", "封禁")
                        } else {
                            listOf("VIP", "普通用户", "封禁")
                        }
                        roles.forEach { r ->
                            PresetChip(r, role == r) { role = r }
                        }
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                        Text(stringResource(R.string.admin_gen_duration), color = c.textSecondary, fontSize = 12.sp, fontWeight = FontWeight.Medium)
                        StannumTextField(
                            value = daysText,
                            onValueChange = { daysText = it.filter { ch -> ch.isDigit() || ch == '-' } },
                            compact = true,
                            mono = true,
                        )
                    }
                }
                SlidingSegmentedControl(
                    options = listOf(
                        "default" to stringResource(R.string.admin_speed_default),
                        "unlimited" to stringResource(R.string.common_unlimited),
                        "custom" to stringResource(R.string.admin_speed_custom),
                    ),
                    selected = speedMode,
                    onSelect = { speedMode = it },
                    compact = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (speedMode == "custom") {
                    StannumTextField(
                        value = customSpeedText,
                        onValueChange = { customSpeedText = it.filter(Char::isDigit) },
                        placeholder = "MB/s",
                        compact = true,
                        mono = true,
                    )
                }
                Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    Text(stringResource(R.string.pwd_new), color = c.textSecondary, fontSize = 12.sp, fontWeight = FontWeight.Medium)
                    StannumTextField(
                        value = newPwd,
                        onValueChange = { newPwd = it },
                        placeholder = stringResource(R.string.pwd_new),
                        compact = true,
                    )
                }
            }
            1 -> {
                val list = detail?.licenses ?: emptyList()
                if (list.isEmpty()) {
                    Text(stringResource(R.string.common_empty), color = c.textTertiary, fontSize = 12.5.sp, modifier = Modifier.padding(vertical = 10.dp))
                } else {
                    StannumCard(cornerRadius = 10.dp) {
                        list.forEachIndexed { idx, lic ->
                            if (idx > 0) InsetDivider()
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(12.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                    TabularMonoText(lic.code, color = c.textPrimary, style = TextStyle(fontSize = 12.sp, fontWeight = FontWeight.Medium))
                                    TabularMonoText(
                                        "${if (lic.unlimitedDuration) "9999y" else "${lic.durationDays}d"} · ${if (lic.unlimitedTraffic) "9999 TB" else "${lic.quotaGb} GB"}",
                                        color = c.textTertiary,
                                        style = TextStyle(fontSize = 11.5.sp),
                                    )
                                }
                                if (lic.status == MobileAdminLicenseStatus.USED && !isTargetSuper) {
                                    DesktopLinkButton(
                                        text = stringResource(R.string.admin_revoke_btn),
                                        enabled = !busy,
                                        onClick = {
                                            busy = true
                                            scope.launch {
                                                repository.adminRevokeUserLicense(user.username, lic.code)
                                                repository.adminGetUserDetail(user.username).onSuccess { detail = it }
                                                busy = false
                                            }
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }
            2 -> {
                val list = detail?.devices ?: emptyList()
                if (list.isEmpty()) {
                    Text(stringResource(R.string.common_empty), color = c.textTertiary, fontSize = 12.5.sp, modifier = Modifier.padding(vertical = 10.dp))
                } else {
                    StannumCard(cornerRadius = 10.dp) {
                        list.forEachIndexed { idx, dev ->
                            if (idx > 0) InsetDivider()
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(12.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                    Text(dev.deviceName, color = c.textPrimary, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                                    TabularMonoText(
                                        "${dev.loginIp.ifBlank { "-" }} · ${dev.deviceHash.take(12)}",
                                        color = c.textTertiary,
                                        style = TextStyle(fontSize = 11.5.sp),
                                    )
                                }
                                Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                                    DesktopIconButton(
                                        icon = if (dev.isBanned) Icons.Outlined.CheckCircle else Icons.Outlined.Block,
                                        contentDescription = null,
                                        tint = if (dev.isBanned) c.success else c.warning,
                                        hoverTone = if (dev.isBanned) IconHoverTone.SUCCESS else IconHoverTone.WARNING,
                                        enabled = !busy,
                                        onClick = {
                                            busy = true
                                            scope.launch {
                                                repository.adminToggleUserDeviceBan(user.username, dev.deviceHash)
                                                repository.adminGetUserDetail(user.username).onSuccess { detail = it }
                                                busy = false
                                            }
                                        },
                                    )
                                    DesktopIconButton(
                                        icon = Icons.Outlined.Delete,
                                        contentDescription = null,
                                        tint = c.danger,
                                        hoverTone = IconHoverTone.DANGER,
                                        enabled = !busy,
                                        onClick = {
                                            busy = true
                                            scope.launch {
                                                repository.adminRemoveUserDevice(user.username, dev.deviceHash)
                                                repository.adminGetUserDetail(user.username).onSuccess { detail = it }
                                                busy = false
                                            }
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }
            else -> {
                StannumCard(cornerRadius = 10.dp) {
                    ResetActionRow(
                        label = stringResource(R.string.admin_reset_traffic),
                        enabled = !busy,
                        onReset = {
                            busy = true
                            scope.launch {
                                repository.adminResetUser(user.username, true, false, false)
                                busy = false
                            }
                        },
                    )
                    InsetDivider()
                    ResetActionRow(
                        label = stringResource(R.string.admin_reset_duration),
                        enabled = !busy,
                        onReset = {
                            busy = true
                            scope.launch {
                                repository.adminResetUser(user.username, false, true, false)
                                busy = false
                            }
                        },
                    )
                    InsetDivider()
                    ResetActionRow(
                        label = stringResource(R.string.admin_reset_devices),
                        enabled = !busy,
                        onReset = {
                            busy = true
                            scope.launch {
                                repository.adminResetUser(user.username, false, false, true)
                                busy = false
                            }
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun ResetActionRow(label: String, enabled: Boolean, onReset: () -> Unit) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 11.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = c.textPrimary, fontSize = 13.sp, fontWeight = FontWeight.Medium)
        DesktopSecondaryButton(
            text = stringResource(R.string.admin_reset_btn),
            enabled = enabled,
            compact = true,
            height = 28.dp,
            onClick = onReset,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class, ExperimentalFoundationApi::class)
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
    val haptics = LocalHapticFeedback.current
    val clipboard = LocalClipboardManager.current
    val copiedToast = stringResource(R.string.toast_copied)
    var dnsOpen by remember { mutableStateOf(false) }
    val sys = snap.system
    val bannedCount = snap.users.count { it.role == "封禁" }
    val unusedLicCount = snap.licenses.count { it.status == MobileAdminLicenseStatus.UNUSED }

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        // .admin-pane-header
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.admin_tab_system),
                color = c.textPrimary,
                fontSize = 20.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.4).sp,
            )
            StannumMetaPill(
                text = stringResource(R.string.admin_sys_healthy),
                dotColor = c.successDot,
            )
        }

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
            compact = true,
            modifier = Modifier.fillMaxWidth(),
        )

        // Desktop 3-Column KPI Grid (.admin-kpi-grid)
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AdminKpiCard(
                label = stringResource(R.string.admin_sys_tunnels),
                value = sys.onlineTunnels.toString(),
                sub = stringResource(R.string.admin_sys_peak, sys.peakTunnels.toInt()),
                modifier = Modifier.weight(1f),
            )
            AdminKpiCard(
                label = stringResource(R.string.admin_sys_users),
                value = snap.users.size.toString(),
                sub = stringResource(R.string.admin_sys_banned, bannedCount),
                modifier = Modifier.weight(1f),
            )
            AdminKpiCard(
                label = stringResource(R.string.admin_sys_licenses),
                value = unusedLicCount.toString(),
                sub = stringResource(R.string.admin_sys_issued, snap.licenses.size),
                modifier = Modifier.weight(1f),
            )
        }

        // System Info Card (.conn-info-card)
        StannumCard {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp)
                    .combinedClickable(
                        onClick = {},
                        onLongClick = {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            clipboard.setText(AnnotatedString(sys.gatewayHost))
                            repository.showToast(copiedToast, ToastTone.SUCCESS)
                        },
                    )
                    .padding(horizontal = 18.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(stringResource(R.string.label_server), color = c.textSecondary, fontSize = 13.sp)
                TabularMonoText(
                    sys.gatewayHost,
                    color = c.textPrimary,
                    style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
                )
            }
            InsetDivider()
            AdminKvRow(stringResource(R.string.label_protocol), sys.protocol)
            InsetDivider()
            AdminKvRow(stringResource(R.string.admin_sys_uptime), formatDuration(sys.uptimeSecs))
            InsetDivider()
            AdminKvRow(
                stringResource(R.string.admin_sys_resources),
                "CPU ${"%.1f".format(sys.cpuUsagePct)}% · ${sys.memoryUsedMb}/${sys.memoryTotalMb} MB",
            )
            InsetDivider()
            Row(
                modifier = Modifier.fillMaxWidth().height(44.dp).padding(start = 18.dp, end = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(stringResource(R.string.admin_sys_dns), color = c.textSecondary, fontSize = 13.sp)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    TabularMonoText(
                        text = sys.dnsServers.joinToString(", ").ifBlank { "-" },
                        color = c.textPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium),
                    )
                    DesktopIconButton(
                        icon = Icons.Outlined.Edit,
                        contentDescription = null,
                        enabled = !busy,
                        size = 26.dp,
                        iconSize = 14.dp,
                        onClick = { dnsOpen = true },
                    )
                }
            }
        }

        // Desktop 2-Column .admin-traffic-card
        StannumCard {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TelemetryBlock(
                    title = stringResource(R.string.admin_sys_throughput),
                    upParts = formatRateParts(sys.totalUpKbps),
                    downParts = formatRateParts(sys.totalDownKbps),
                    modifier = Modifier.weight(1f),
                )
                VerticalDivider(
                    modifier = Modifier.height(60.dp).padding(horizontal = 14.dp),
                    thickness = 1.dp,
                    color = c.rowDivider,
                )
                TelemetryBlock(
                    title = stringResource(R.string.admin_sys_today_total),
                    upParts = formatSignedParts(sys.todayUpBytes.toLong()),
                    downParts = formatSignedParts(sys.todayDownBytes.toLong()),
                    modifier = Modifier.weight(1f),
                )
            }
        }

        // Enhanced Traffic Chart Card (1:1 AdminTrafficChart.vue)
        StannumCard {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.admin_sys_traffic_trend),
                        color = c.textPrimary,
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    if (analytics != null) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Box(modifier = Modifier.size(6.dp).clip(CircleShape).background(CHART_RX_BLUE))
                            TabularMonoText(
                                text = formatSignedBytes(analytics.totalRxBytes.toLong()),
                                color = c.textSecondary,
                                style = TextStyle(fontSize = 11.sp),
                            )
                            Box(modifier = Modifier.size(6.dp).clip(CircleShape).background(CHART_TX_GREEN))
                            TabularMonoText(
                                text = formatSignedBytes(analytics.totalTxBytes.toLong()),
                                color = c.textSecondary,
                                style = TextStyle(fontSize = 11.sp),
                            )
                        }
                    }
                }

                FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf("1m", "15m", "1h", "24h", "7d", "30d", "1y").forEach { r ->
                        PresetChip(r, trafficRange == r) { onRangeChange(r) }
                    }
                }

                TrafficAreaLineChart(
                    analytics = analytics,
                    range = trafficRange,
                    modifier = Modifier.fillMaxWidth().height(148.dp),
                )

                if (analytics != null && analytics.topClients.isNotEmpty()) {
                    HorizontalDivider(thickness = 1.dp, color = c.rowDivider)
                    GroupSectionLabel(stringResource(R.string.admin_sys_top_clients))
                    analytics.topClients.take(5).forEach { client ->
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                    Text(client.username, color = c.textPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                                    if (client.deviceName.isNotBlank()) {
                                        Text("· ${client.deviceName}", color = c.textTertiary, fontSize = 11.5.sp)
                                    }
                                }
                                TabularMonoText(
                                    "${formatSignedBytes(client.totalBytes.toLong())} (${"%.1f".format(client.sharePct)}%)",
                                    color = c.textSecondary,
                                    style = TextStyle(fontSize = 11.5.sp),
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(4.dp)
                                    .clip(CircleShape)
                                    .background(c.subtle),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth((client.sharePct / 100.0).toFloat().coerceIn(0.02f, 1f))
                                        .height(4.dp)
                                        .clip(CircleShape)
                                        .background(CHART_RX_BLUE),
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
        StannumDialog(
            title = stringResource(R.string.admin_sys_dns),
            dismissible = !busy,
            onDismiss = { dnsOpen = false },
            maxWidth = 380.dp,
            footer = {
                DesktopSecondaryButton(
                    text = stringResource(R.string.common_cancel),
                    enabled = !busy,
                    compact = true,
                    onClick = { dnsOpen = false },
                )
                DesktopPrimaryButton(
                    text = stringResource(R.string.common_save),
                    loading = busy,
                    enabled = !busy && items.isNotEmpty(),
                    compact = true,
                    onClick = {
                        setBusy(true)
                        scope.launch {
                            val res = repository.adminUpdateDns(items)
                            setBusy(false)
                            if (res.isSuccess) dnsOpen = false
                        }
                    },
                )
            },
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                StannumTextField(
                    value = draft,
                    onValueChange = { draft = it },
                    placeholder = "1.1.1.1",
                    compact = true,
                    mono = true,
                    modifier = Modifier.weight(1f),
                )
                DesktopSecondaryButton(
                    text = stringResource(R.string.common_add),
                    enabled = items.size < 4,
                    compact = true,
                    height = 34.dp,
                    onClick = {
                        val ip = draft.trim()
                        if (ip.isNotEmpty() && ip !in items) {
                            items = items + ip
                            draft = ""
                        }
                    },
                )
            }
            StannumCard(cornerRadius = 10.dp) {
                if (items.isEmpty()) {
                    Text(stringResource(R.string.common_empty), color = c.textTertiary, fontSize = 12.5.sp, modifier = Modifier.padding(14.dp))
                } else {
                    items.forEachIndexed { idx, ip ->
                        if (idx > 0) InsetDivider()
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 9.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            TabularMonoText(ip, color = c.textPrimary, style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium))
                            DesktopIconButton(
                                icon = Icons.Outlined.Delete,
                                contentDescription = null,
                                tint = c.danger,
                                hoverTone = IconHoverTone.DANGER,
                                onClick = { items = items.filterIndexed { i, _ -> i != idx } },
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun TrafficAreaLineChart(
    analytics: MobileTrafficAnalytics?,
    range: String,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    val points = analytics?.points ?: emptyList()
    var scrubIdx by remember(points) { mutableStateOf<Int?>(null) }

    if (points.isEmpty()) {
        Box(modifier = modifier, contentAlignment = Alignment.Center) {
            Text(stringResource(R.string.common_empty), color = c.textTertiary, fontSize = 12.5.sp)
        }
        return
    }

    val fmtPattern = when (range) {
        "1m" -> "HH:mm:ss"
        "15m", "1h", "24h" -> "HH:mm"
        else -> "M/d"
    }
    val formatter = remember(fmtPattern) { SimpleDateFormat(fmtPattern, Locale.getDefault()) }

    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Box(modifier = modifier) {
            Canvas(
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(points) {
                        detectTapGestures { offset ->
                            if (points.size > 1) {
                                val ratio = (offset.x / size.width).coerceIn(0f, 1f)
                                scrubIdx = kotlin.math.round(ratio * (points.size - 1)).toInt()
                            }
                        }
                    }
                    .pointerInput(points) {
                        detectHorizontalDragGestures(
                            onDragEnd = { scrubIdx = null },
                            onDragCancel = { scrubIdx = null },
                            onHorizontalDrag = { change, _ ->
                                if (points.size > 1) {
                                    val ratio = (change.position.x / size.width).coerceIn(0f, 1f)
                                    scrubIdx = kotlin.math.round(ratio * (points.size - 1)).toInt()
                                }
                            },
                        )
                    },
            ) {
                val maxVal = points.maxOf { maxOf(it.rxBytes, it.txBytes) }.coerceAtLeast(1024uL).toFloat()
                val padT = 10f
                val padB = 6f
                val plotH = (size.height - padT - padB).coerceAtLeast(1f)
                val stepX = if (points.size > 1) size.width / (points.size - 1) else size.width

                // Dashed horizontal gridlines
                val dash = PathEffect.dashPathEffect(floatArrayOf(6f, 6f), 0f)
                drawLine(c.borderSubtle, Offset(0f, padT), Offset(size.width, padT), strokeWidth = 1f, pathEffect = dash)
                drawLine(c.borderSubtle, Offset(0f, padT + plotH / 2f), Offset(size.width, padT + plotH / 2f), strokeWidth = 1f, pathEffect = dash)
                drawLine(c.borderDefault, Offset(0f, size.height - padB), Offset(size.width, size.height - padB), strokeWidth = 1.2f)

                val rxPath = Path()
                val txPath = Path()
                val rxArea = Path()

                points.forEachIndexed { i, pt ->
                    val x = stepX * i
                    val rxY = padT + plotH - (pt.rxBytes.toFloat() / maxVal) * plotH
                    val txY = padT + plotH - (pt.txBytes.toFloat() / maxVal) * plotH
                    if (i == 0) {
                        rxPath.moveTo(x, rxY)
                        txPath.moveTo(x, txY)
                        rxArea.moveTo(x, size.height - padB)
                        rxArea.lineTo(x, rxY)
                    } else {
                        rxPath.lineTo(x, rxY)
                        txPath.lineTo(x, txY)
                        rxArea.lineTo(x, rxY)
                    }
                }
                rxArea.lineTo(stepX * (points.size - 1), size.height - padB)
                rxArea.close()

                drawPath(rxArea, color = CHART_RX_BLUE.copy(alpha = 0.12f))
                drawPath(rxPath, color = CHART_RX_BLUE, style = Stroke(width = 3.6f, cap = StrokeCap.Round, join = StrokeJoin.Round))
                drawPath(txPath, color = CHART_TX_GREEN, style = Stroke(width = 3.2f, cap = StrokeCap.Round, join = StrokeJoin.Round))

                scrubIdx?.let { idx ->
                    val x = stepX * idx.coerceIn(0, points.lastIndex)
                    drawLine(
                        color = c.textDisabled,
                        start = Offset(x, padT),
                        end = Offset(x, size.height - padB),
                        strokeWidth = 1.4f,
                        pathEffect = PathEffect.dashPathEffect(floatArrayOf(4f, 4f), 0f),
                    )
                }
            }

            scrubIdx?.let { idx ->
                val pt = points.getOrNull(idx) ?: return@let
                val timeLabel = formatter.format(Date(pt.tsUnix.toLong() * 1000L))
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .clip(RoundedCornerShape(6.dp))
                        .background(c.surfaceElevated)
                        .border(1.dp, c.borderSubtle, RoundedCornerShape(6.dp))
                        .padding(horizontal = 8.dp, vertical = 3.dp),
                ) {
                    TabularMonoText(
                        text = "$timeLabel · ↑${formatSignedBytes(pt.rxBytes.toLong())} · ↓${formatSignedBytes(pt.txBytes.toLong())}",
                        color = c.textPrimary,
                        style = TextStyle(fontSize = 10.5.sp),
                    )
                }
            }
        }

        if (points.size >= 2) {
            val mid = points[points.size / 2]
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                TabularMonoText(formatter.format(Date(points.first().tsUnix.toLong() * 1000L)), color = c.textTertiary, style = TextStyle(fontSize = 10.sp))
                TabularMonoText(formatter.format(Date(mid.tsUnix.toLong() * 1000L)), color = c.textTertiary, style = TextStyle(fontSize = 10.sp))
                TabularMonoText(formatter.format(Date(points.last().tsUnix.toLong() * 1000L)), color = c.textTertiary, style = TextStyle(fontSize = 10.sp))
            }
        }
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

    val resp = data
    val cpuTint = heatAlpha(((resp?.avgCpuPct ?: 0.0) / 100.0).toFloat())
    val memTint = heatAlpha(((resp?.avgMemMb ?: 0u).toFloat() / 16384f))

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.admin_tab_behavior),
                color = c.textPrimary,
                fontSize = 20.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.4).sp,
            )
            StannumMetaPill(text = (resp?.totalRecords ?: 0uL).toString())
        }

        // 2x2 Task Manager KPI Grid with desktop heat tinting
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AdminKpiCard(
                label = stringResource(R.string.admin_behavior_clients),
                value = (resp?.clients?.size ?: 0).toString(),
                modifier = Modifier.weight(1f),
            )
            AdminKpiCard(
                label = stringResource(R.string.admin_behavior_traffic),
                value = formatSignedBytes(((resp?.totalRxBytes ?: 0uL) + (resp?.totalTxBytes ?: 0uL)).toLong()),
                modifier = Modifier.weight(1f),
                compactValue = true,
            )
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AdminKpiCard(
                label = stringResource(R.string.admin_behavior_cpu),
                value = "${"%.1f".format(resp?.avgCpuPct ?: 0.0)}%",
                tintBg = if (cpuTint > 0f) CHART_AMBER.copy(alpha = cpuTint) else null,
                modifier = Modifier.weight(1f),
            )
            AdminKpiCard(
                label = stringResource(R.string.admin_behavior_mem),
                value = "${resp?.avgMemMb ?: 0u} MB",
                tintBg = if (memTint > 0f) CHART_RX_BLUE.copy(alpha = memTint) else null,
                modifier = Modifier.weight(1f),
                compactValue = true,
            )
        }

        // Filter Bar
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box {
                DesktopSecondaryButton(
                    text = if (selectedUser == "all") stringResource(R.string.common_all) else selectedUser,
                    compact = true,
                    height = 34.dp,
                    onClick = { userMenuOpen = true },
                )
                DropdownMenu(
                    expanded = userMenuOpen,
                    onDismissRequest = { userMenuOpen = false },
                    modifier = Modifier.background(c.surface),
                ) {
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.common_all), color = c.textPrimary) },
                        onClick = { userMenuOpen = false; onUserChange("all") },
                    )
                    snap.users.forEach { u ->
                        DropdownMenuItem(
                            text = { Text(if (u.online) "${u.username} ●" else u.username, color = c.textPrimary) },
                            onClick = { userMenuOpen = false; onUserChange(u.username) },
                        )
                    }
                }
            }
            StannumTextField(
                value = search,
                onValueChange = { search = it },
                placeholder = stringResource(R.string.admin_search_hint),
                compact = true,
                leadingIcon = Icons.Outlined.Search,
                modifier = Modifier.weight(1f),
            )
        }

        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            listOf("5m", "1h", "24h", "7d", "30d").forEach { r ->
                PresetChip(r, range == r) { range = r }
            }
        }

        // Live Client Resource Pills (.tm-client-strip)
        val clients = resp?.clients ?: emptyList()
        if (clients.isNotEmpty()) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                clients.forEach { client ->
                    StannumMetaPill(
                        text = "${client.username} · ${client.deviceName} · CPU ${"%.1f".format(client.clientCpuPct)}% · ${client.clientMemUsedMb}MB",
                        dotColor = if (client.online) c.successDot else c.textDisabled,
                    )
                }
            }
        }

        // Task Manager Audit Records
        val records = resp?.records ?: emptyList()
        val maxTraffic = (records.maxOfOrNull { it.rxBytes + it.txBytes } ?: 1uL).coerceAtLeast(1uL).toFloat()
        StannumCard {
            if (records.isEmpty()) {
                Text(stringResource(R.string.common_empty), color = c.textTertiary, fontSize = 12.5.sp, modifier = Modifier.padding(20.dp))
            } else {
                records.take(100).forEachIndexed { idx, row ->
                    if (idx > 0) InsetDivider()
                    val trafficRatio = ((row.rxBytes + row.txBytes).toFloat() / maxTraffic).coerceIn(0f, 1f)
                    val cpuRatio = (row.cpuPct / 100.0).toFloat().coerceIn(0f, 1f)
                    Column(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                modifier = Modifier.weight(1f),
                            ) {
                                Text(
                                    text = row.appName,
                                    color = c.textPrimary,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (row.pid > 0u) {
                                    TabularMonoText(row.pid.toString(), color = c.textTertiary, style = TextStyle(fontSize = 11.sp))
                                }
                            }
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                StannumTagMuted(row.protocol)
                                TabularMonoText(row.timeText.substringAfter(' '), color = c.textTertiary, style = TextStyle(fontSize = 11.sp))
                            }
                        }
                        TabularMonoText(
                            text = "${row.username} · ${row.srcIp} → ${row.dstIp}",
                            color = c.textSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            style = TextStyle(fontSize = 11.5.sp),
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            HeatTag("↑${formatSignedBytes(row.txBytes.toLong())} ↓${formatSignedBytes(row.rxBytes.toLong())}", CHART_TX_GREEN, trafficRatio)
                            HeatTag("CPU ${"%.1f".format(row.cpuPct)}%", CHART_AMBER, cpuRatio)
                            if (row.memMb > 0u) {
                                HeatTag("${row.memMb} MB", CHART_RX_BLUE, (row.memMb.toFloat() / 4096f).coerceIn(0f, 1f))
                            }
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
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.admin_tab_audit),
                color = c.textPrimary,
                fontSize = 20.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.4).sp,
            )
            StannumMetaPill(text = snap.auditLogs.size.toString())
        }
        StannumCard {
            if (snap.auditLogs.isEmpty()) {
                Text(stringResource(R.string.common_empty), color = c.textTertiary, fontSize = 12.5.sp, modifier = Modifier.padding(20.dp))
            } else {
                snap.auditLogs.forEachIndexed { idx, entry ->
                    if (idx > 0) InsetDivider()
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.Top,
                    ) {
                        Column(
                            modifier = Modifier.weight(1f).padding(end = 10.dp),
                            verticalArrangement = Arrangement.spacedBy(3.dp),
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                StannumTagMuted(entry.action)
                                TabularMonoText(
                                    text = entry.target,
                                    color = c.textPrimary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold),
                                )
                            }
                            Text(
                                text = entry.detail,
                                color = c.textTertiary,
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                            )
                        }
                        Column(
                            horizontalAlignment = Alignment.End,
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            TabularMonoText(entry.operator, color = c.textSecondary, style = TextStyle(fontSize = 11.sp))
                            TabularMonoText(entry.time, color = c.textTertiary, style = TextStyle(fontSize = 10.5.sp))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun AdminKpiCard(
    label: String,
    value: String,
    modifier: Modifier = Modifier,
    sub: String? = null,
    tintBg: Color? = null,
    compactValue: Boolean = false,
) {
    val c = LocalStannumColors.current
    StannumCard(modifier = modifier) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .then(if (tintBg != null) Modifier.background(tintBg) else Modifier)
                .padding(horizontal = 12.dp, vertical = 11.dp),
            verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            Text(
                text = label,
                color = c.textTertiary,
                fontSize = 11.5.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            TabularMonoText(
                text = value,
                color = c.textPrimary,
                style = TextStyle(
                    fontSize = if (compactValue) 16.sp else 20.sp,
                    fontWeight = FontWeight.SemiBold,
                    letterSpacing = (-0.4).sp,
                ),
                maxLines = 1,
            )
            if (sub != null) {
                TabularMonoText(
                    text = sub,
                    color = c.textTertiary,
                    style = TextStyle(fontSize = 10.5.sp),
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
private fun AdminKvRow(label: String, value: String) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(44.dp)
            .padding(horizontal = 18.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = c.textSecondary, fontSize = 13.sp)
        TabularMonoText(
            text = value,
            color = c.textPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
        )
    }
}

@Composable
private fun PresetChip(label: String, active: Boolean, onClick: () -> Unit) {
    val c = LocalStannumColors.current
    val shape = RoundedCornerShape(6.dp)
    Box(
        modifier = Modifier
            .height(23.dp)
            .clip(shape)
            .background(if (active) c.brandSoft else c.subtle)
            .border(1.dp, if (active) c.brand else c.borderSubtle, shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        TabularMonoText(
            text = label,
            color = if (active) c.brand else c.textSecondary,
            style = TextStyle(fontSize = 11.sp, fontWeight = FontWeight.Medium),
        )
    }
}

@Composable
private fun HeatTag(text: String, tint: Color, ratio: Float) {
    val alpha = 0.08f + ratio.coerceIn(0f, 1f) * 0.24f
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(tint.copy(alpha = alpha))
            .padding(horizontal = 6.dp, vertical = 2.dp),
    ) {
        TabularMonoText(
            text = text,
            color = LocalStannumColors.current.textPrimary,
            style = TextStyle(fontSize = 11.sp),
        )
    }
}

private fun heatAlpha(ratio: Float): Float {
    val clamped = ratio.coerceIn(0f, 1f)
    return if (clamped <= 0.01f) 0f else 0.06f + clamped * 0.24f
}
