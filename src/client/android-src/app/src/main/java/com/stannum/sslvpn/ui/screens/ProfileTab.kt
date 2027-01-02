package com.stannum.sslvpn.ui.screens

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Logout
import androidx.compose.material.icons.rounded.AdminPanelSettings
import androidx.compose.material.icons.rounded.AllInclusive
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.GroupSectionLabel
import com.stannum.sslvpn.ui.components.IconTile
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.InsetGroupedCard
import com.stannum.sslvpn.ui.components.PrimaryActionButton
import com.stannum.sslvpn.ui.components.RoleCornerBadge
import com.stannum.sslvpn.ui.components.SoftDangerButton
import com.stannum.sslvpn.ui.components.TabularMonoText
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.theme.IconTileTone
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileSnapshot

private const val INFINITE_DURATION_DAYS = 1000 * 365

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ProfileTab(
    snapshot: MobileSnapshot,
    repository: StannumRepository,
    onOpenAdmin: () -> Unit,
    onBeforeLogout: () -> Unit,
) {
    val c = LocalStannumColors.current
    val scope = rememberCoroutineScope()
    val clipboard = LocalClipboardManager.current
    val avatarBitmap by repository.avatarBitmap.collectAsState()

    var showKey by remember { mutableStateOf(false) }
    var historySheetOpen by remember { mutableStateOf(false) }
    var changePwdOpen by remember { mutableStateOf(false) }
    var logoutSheetOpen by remember { mutableStateOf(false) }

    val copiedToast = stringResource(R.string.toast_copied)
    val pwdChangedToast = stringResource(R.string.toast_pwd_changed)
    val isAdmin = snapshot.role == "超级管理员" || snapshot.role == "管理员"

    val avatarPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent(),
    ) { uri ->
        if (uri != null) {
            scope.launch { repository.saveAvatarFromUri(uri) }
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(
            text = stringResource(R.string.tab_profile),
            color = c.textPrimary,
            fontSize = 22.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = (-0.44).sp,
        )

        // Identity Header Card with Avatar + Role Corner Badge
        InsetGroupedCard {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Box(modifier = Modifier.size(56.dp)) {
                        Box(
                            modifier = Modifier
                                .size(54.dp)
                                .clip(CircleShape)
                                .background(c.subtle)
                                .border(0.5.dp, c.borderDefault, CircleShape),
                            contentAlignment = Alignment.Center,
                        ) {
                            val bmp = avatarBitmap
                            if (bmp != null) {
                                Image(
                                    bitmap = bmp.asImageBitmap(),
                                    contentDescription = snapshot.username,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier.fillMaxSize(),
                                )
                            } else {
                                Icon(
                                    imageVector = Icons.Rounded.Person,
                                    contentDescription = null,
                                    tint = c.textTertiary,
                                    modifier = Modifier.size(28.dp),
                                )
                            }
                        }
                        RoleCornerBadge(
                            role = snapshot.role,
                            modifier = Modifier.align(Alignment.BottomEnd),
                        )
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            text = snapshot.username,
                            color = c.textPrimary,
                            fontSize = 17.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        TabularMonoText(
                            text = "${snapshot.boundDeviceCount} / ${if (snapshot.maxDeviceCount == 0u) "∞" else snapshot.maxDeviceCount}",
                            color = c.textTertiary,
                            style = TextStyle(fontSize = 12.5.sp),
                        )
                    }
                }
                OutlinedButton(
                    onClick = { avatarPicker.launch("image/*") },
                    shape = RoundedCornerShape(8.dp),
                ) {
                    Text(stringResource(R.string.profile_change_avatar), fontSize = 12.sp)
                }
            }
        }

        // License & Quota Group
        Column {
            GroupSectionLabel(stringResource(R.string.profile_group_license))
            InsetGroupedCard {
                ProfileRow(
                    label = stringResource(R.string.profile_activated_at),
                    value = snapshot.activatedAt.takeIf { it.isNotBlank() && it != "免激活" } ?: "—",
                )
                InsetDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(stringResource(R.string.label_expires), color = c.textSecondary, fontSize = 13.5.sp)
                    if (snapshot.daysRemaining > INFINITE_DURATION_DAYS) {
                        Icon(
                            imageVector = Icons.Rounded.AllInclusive,
                            contentDescription = stringResource(R.string.common_unlimited),
                            tint = c.brand,
                            modifier = Modifier.size(20.dp),
                        )
                    } else {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            TabularMonoText(
                                text = snapshot.expiresAt.ifBlank { "—" },
                                color = c.textPrimary,
                                style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
                            )
                            if (snapshot.daysRemaining < 7) {
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(6.dp))
                                        .background(if (snapshot.daysRemaining <= 0) c.dangerBg else c.warningBg)
                                        .padding(horizontal = 6.dp, vertical = 2.dp),
                                ) {
                                    Text(
                                        text = if (snapshot.daysRemaining <= 0) stringResource(R.string.profile_expired)
                                        else "${snapshot.daysRemaining}d",
                                        color = if (snapshot.daysRemaining <= 0) c.danger else c.warning,
                                        fontSize = 12.sp,
                                        fontWeight = FontWeight.Medium,
                                    )
                                }
                            }
                        }
                    }
                }
                InsetDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(stringResource(R.string.profile_speed_limit), color = c.textSecondary, fontSize = 13.5.sp)
                    if (snapshot.speedLimitMbs == null) {
                        Icon(
                            imageVector = Icons.Rounded.AllInclusive,
                            contentDescription = stringResource(R.string.common_unlimited),
                            tint = c.brand,
                            modifier = Modifier.size(20.dp),
                        )
                    } else {
                        TabularMonoText(
                            text = "${snapshot.speedLimitMbs} MB/s",
                            color = c.textPrimary,
                            style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
                        )
                    }
                }
                InsetDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(stringResource(R.string.field_activation_code), color = c.textSecondary, fontSize = 13.5.sp)
                    if (snapshot.licenseKeyFull.isBlank()) {
                        Text("—", color = c.textTertiary, modifier = Modifier.padding(end = 10.dp))
                    } else {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            TabularMonoText(
                                text = if (showKey) snapshot.licenseKeyFull else snapshot.licenseKeyMasked,
                                color = c.textPrimary,
                                style = TextStyle(fontSize = 12.sp),
                            )
                            IconButton(onClick = { showKey = !showKey }, modifier = Modifier.size(32.dp)) {
                                Icon(
                                    imageVector = if (showKey) Icons.Rounded.VisibilityOff else Icons.Rounded.Visibility,
                                    contentDescription = null,
                                    tint = c.textTertiary,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                            IconButton(
                                onClick = {
                                    clipboard.setText(AnnotatedString(snapshot.licenseKeyFull))
                                    repository.showToast(copiedToast, ToastTone.SUCCESS)
                                },
                                modifier = Modifier.size(32.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.ContentCopy,
                                    contentDescription = stringResource(R.string.common_copy),
                                    tint = c.textTertiary,
                                    modifier = Modifier.size(15.dp),
                                )
                            }
                        }
                    }
                }
                InsetDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { historySheetOpen = true }
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        IconTile(Icons.Rounded.History, IconTileTone.SLATE)
                        Text(stringResource(R.string.profile_license_history), color = c.textPrimary, fontSize = 14.sp)
                    }
                    Icon(Icons.Rounded.ChevronRight, contentDescription = null, tint = c.textTertiary)
                }
            }
        }

        // Security Group
        Column {
            GroupSectionLabel(stringResource(R.string.profile_group_security))
            InsetGroupedCard {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { changePwdOpen = true }
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(Icons.Rounded.Lock, IconTileTone.BLUE)
                        Text(stringResource(R.string.profile_change_password), color = c.textPrimary, fontSize = 14.sp)
                    }
                    Icon(Icons.Rounded.ChevronRight, contentDescription = null, tint = c.textTertiary)
                }
            }
        }

        // Admin Console Entry (only visible to admins)
        if (isAdmin) {
            InsetGroupedCard {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { onOpenAdmin() }
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(Icons.Rounded.AdminPanelSettings, IconTileTone.INDIGO)
                        Text(
                            text = stringResource(R.string.admin_title),
                            color = c.textPrimary,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    Icon(Icons.Rounded.ChevronRight, contentDescription = null, tint = c.textTertiary)
                }
            }
        }

        // Sign Out
        OutlinedButton(
            onClick = { logoutSheetOpen = true },
            shape = RoundedCornerShape(12.dp),
            modifier = Modifier.fillMaxWidth().height(48.dp),
        ) {
            Icon(Icons.AutoMirrored.Rounded.Logout, contentDescription = null, tint = c.danger, modifier = Modifier.size(18.dp))
            Spacer(Modifier.size(8.dp))
            Text(stringResource(R.string.action_logout), color = c.danger, fontWeight = FontWeight.SemiBold)
        }
    }

    // License History Sheet
    if (historySheetOpen) {
        ModalBottomSheet(
            onDismissRequest = { historySheetOpen = false },
            containerColor = c.surface,
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = stringResource(R.string.profile_license_history),
                    color = c.textPrimary,
                    fontSize = 17.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                if (snapshot.licenseHistory.isEmpty()) {
                    Text(
                        text = stringResource(R.string.common_empty),
                        color = c.textTertiary,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(vertical = 18.dp),
                    )
                } else {
                    InsetGroupedCard {
                        snapshot.licenseHistory.forEachIndexed { idx, rec ->
                            if (idx > 0) InsetDivider()
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        clipboard.setText(AnnotatedString(rec.licenseKey))
                                        repository.showToast(copiedToast, ToastTone.SUCCESS)
                                    }
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                    TabularMonoText(rec.licenseKey, color = c.textPrimary, style = TextStyle(fontSize = 12.5.sp))
                                    TabularMonoText(rec.activatedAt, color = c.textTertiary, style = TextStyle(fontSize = 12.sp))
                                }
                                TabularMonoText(rec.duration, color = c.brand, style = TextStyle(fontSize = 12.sp, fontWeight = FontWeight.Medium))
                            }
                        }
                    }
                }
                Spacer(Modifier.height(16.dp))
            }
        }
    }

    // Change Password Sheet
    if (changePwdOpen) {
        var newPwd by remember { mutableStateOf("") }
        var confirmPwd by remember { mutableStateOf("") }
        var errMsg by remember { mutableStateOf("") }
        var saving by remember { mutableStateOf(false) }
        val errMin = stringResource(R.string.pwd_err_min)
        val errMismatch = stringResource(R.string.pwd_err_mismatch)

        ModalBottomSheet(
            onDismissRequest = { changePwdOpen = false },
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            containerColor = c.surface,
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(stringResource(R.string.profile_change_password), color = c.textPrimary, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                OutlinedTextField(
                    value = newPwd,
                    onValueChange = { newPwd = it; errMsg = "" },
                    label = { Text(stringResource(R.string.pwd_new)) },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = confirmPwd,
                    onValueChange = { confirmPwd = it; errMsg = "" },
                    label = { Text(stringResource(R.string.pwd_confirm)) },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                    modifier = Modifier.fillMaxWidth(),
                )
                if (errMsg.isNotBlank()) {
                    Text(errMsg, color = c.danger, fontSize = 12.5.sp)
                }
                PrimaryActionButton(
                    text = stringResource(R.string.common_save),
                    loading = saving,
                    enabled = !saving,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        when {
                            newPwd.length < 8 || !newPwd.any { it.isLetter() } || !newPwd.any { it.isDigit() } -> errMsg = errMin
                            newPwd != confirmPwd -> errMsg = errMismatch
                            else -> {
                                saving = true
                                scope.launch {
                                    val res = repository.changePassword(newPwd)
                                    saving = false
                                    if (res.isSuccess) {
                                        changePwdOpen = false
                                        repository.showToast(pwdChangedToast, ToastTone.SUCCESS)
                                    }
                                }
                            }
                        }
                    },
                )
                Spacer(Modifier.height(14.dp))
            }
        }
    }

    // Logout Confirmation Sheet
    if (logoutSheetOpen) {
        var clearSaved by remember { mutableStateOf(false) }
        ModalBottomSheet(
            onDismissRequest = { logoutSheetOpen = false },
            containerColor = c.surface,
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(stringResource(R.string.logout_confirm_title), color = c.textPrimary, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.clickable { clearSaved = !clearSaved },
                ) {
                    Checkbox(
                        checked = clearSaved,
                        onCheckedChange = { clearSaved = it },
                        colors = CheckboxDefaults.colors(checkedColor = c.brand),
                    )
                    Text(stringResource(R.string.logout_clear_password), color = c.textSecondary, fontSize = 13.5.sp)
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    TextButton(
                        onClick = { logoutSheetOpen = false },
                        modifier = Modifier.weight(1f).height(48.dp),
                    ) {
                        Text(stringResource(R.string.common_cancel), color = c.textSecondary)
                    }
                    SoftDangerButton(
                        text = stringResource(R.string.action_logout),
                        modifier = Modifier.weight(1f),
                        onClick = {
                            logoutSheetOpen = false
                            onBeforeLogout()
                            scope.launch { repository.logout(clearSaved) }
                        },
                    )
                }
                Spacer(Modifier.height(14.dp))
            }
        }
    }
}

@Composable
private fun ProfileRow(label: String, value: String) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = c.textSecondary, fontSize = 13.5.sp)
        TabularMonoText(
            text = value,
            color = c.textPrimary,
            style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
        )
    }
}
