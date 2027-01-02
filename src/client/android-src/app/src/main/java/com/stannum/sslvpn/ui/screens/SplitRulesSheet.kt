package com.stannum.sslvpn.ui.screens

import android.content.Intent
import android.content.pm.PackageManager
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.DesktopCheckbox
import com.stannum.sslvpn.ui.components.DesktopLinkButton
import com.stannum.sslvpn.ui.components.DesktopPrimaryButton
import com.stannum.sslvpn.ui.components.DesktopSecondaryButton
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.SegmentTone
import com.stannum.sslvpn.ui.components.SegmentedOption
import com.stannum.sslvpn.ui.components.SlidingSegmentedControlRich
import com.stannum.sslvpn.ui.components.StannumCard
import com.stannum.sslvpn.ui.components.StannumDialog
import com.stannum.sslvpn.ui.components.StannumTextField
import com.stannum.sslvpn.ui.components.TabularMonoText
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.stannum_android_ffi.MobileProxyMode
import uniffi.stannum_android_ffi.MobileSnapshot
import uniffi.stannum_android_ffi.MobileSplitRule

private data class InstalledAppEntry(
    val packageName: String,
    val label: String,
)

@Composable
fun SplitRulesSheet(
    snapshot: MobileSnapshot,
    repository: StannumRepository,
    onDismiss: () -> Unit,
) {
    val c = LocalStannumColors.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val savedToast = stringResource(R.string.toast_saved)

    var defaultAction by remember { mutableStateOf(snapshot.splitDefaultAction) }
    var search by remember { mutableStateOf("") }
    var installedApps by remember { mutableStateOf<List<InstalledAppEntry>>(emptyList()) }
    var selectedPackages by remember {
        mutableStateOf(
            snapshot.splitRules
                .filter { it.enabled }
                .flatMap { it.applications.split(';', ',').map(String::trim) }
                .filter { it.isNotEmpty() }
                .toSet(),
        )
    }

    LaunchedEffect(Unit) {
        installedApps = withContext(Dispatchers.IO) {
            val pm = context.packageManager
            val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
            pm.queryIntentActivities(intent, PackageManager.MATCH_ALL)
                .mapNotNull { ri ->
                    val pkg = ri.activityInfo?.packageName ?: return@mapNotNull null
                    if (pkg == context.packageName) return@mapNotNull null
                    val label = ri.loadLabel(pm).toString().ifBlank { pkg }
                    InstalledAppEntry(pkg, label)
                }
                .distinctBy { it.packageName }
                .sortedBy { it.label.lowercase() }
        }
    }

    val filtered = remember(installedApps, search) {
        val q = search.trim().lowercase()
        if (q.isEmpty()) installedApps
        else installedApps.filter {
            it.label.lowercase().contains(q) || it.packageName.lowercase().contains(q)
        }
    }

    StannumDialog(
        title = stringResource(R.string.split_title),
        onDismiss = onDismiss,
        maxWidth = 520.dp,
        footer = {
            DesktopSecondaryButton(
                text = stringResource(R.string.common_cancel),
                compact = true,
                onClick = onDismiss,
            )
            DesktopPrimaryButton(
                text = stringResource(R.string.common_save),
                compact = true,
                onClick = {
                    val ruleAction = if (defaultAction == MobileProxyMode.DIRECT) MobileProxyMode.PROXY
                    else MobileProxyMode.DIRECT
                    val rules = selectedPackages.sorted().map { pkg ->
                        val label = installedApps.firstOrNull { it.packageName == pkg }?.label ?: pkg
                        MobileSplitRule(
                            id = "app-$pkg",
                            name = label,
                            applications = pkg,
                            action = ruleAction,
                            enabled = true,
                        )
                    }
                    scope.launch {
                        val res = repository.updateSplitRules(defaultAction, rules)
                        if (res.isSuccess) {
                            repository.showToast(savedToast, ToastTone.SUCCESS)
                            onDismiss()
                        }
                    }
                },
            )
        },
    ) {
        // Quick Search Bar
        StannumTextField(
            value = search,
            onValueChange = { search = it },
            placeholder = stringResource(R.string.split_search_hint),
            compact = true,
            leadingIcon = Icons.Outlined.Search,
        )

        // Minimalist Inset Grouped Rules List
        StannumCard(cornerRadius = 10.dp) {
            if (filtered.isEmpty()) {
                Text(
                    text = stringResource(R.string.common_empty),
                    color = c.textTertiary,
                    fontSize = 12.5.sp,
                    modifier = Modifier.padding(18.dp),
                )
            } else {
                LazyColumn(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 260.dp),
                ) {
                    itemsIndexed(filtered, key = { _, item -> item.packageName }) { idx, app ->
                        if (idx > 0) InsetDivider()
                        val checked = app.packageName in selectedPackages
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    selectedPackages = if (!checked) selectedPackages + app.packageName
                                    else selectedPackages - app.packageName
                                }
                                .padding(horizontal = 14.dp, vertical = 9.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            DesktopCheckbox(
                                checked = checked,
                                onCheckedChange = { next ->
                                    selectedPackages = if (next) selectedPackages + app.packageName
                                    else selectedPackages - app.packageName
                                },
                            )
                            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                                Text(
                                    text = app.label,
                                    color = c.textPrimary,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                TabularMonoText(
                                    text = app.packageName,
                                    color = c.textTertiary,
                                    style = TextStyle(fontSize = 11.sp),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }
        }

        // Pinned Default Policy Card (1:1 SplitRulesWindow.vue)
        StannumCard(cornerRadius = 10.dp) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 14.dp, vertical = 11.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(
                    modifier = Modifier.weight(1f).padding(end = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text(
                        text = stringResource(R.string.split_other_apps),
                        color = c.textPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    Text(
                        text = stringResource(R.string.split_other_apps_desc),
                        color = c.textTertiary,
                        fontSize = 11.5.sp,
                    )
                }
                SlidingSegmentedControlRich(
                    options = listOf(
                        SegmentedOption(MobileProxyMode.DIRECT, "Direct", SegmentTone.DIRECT),
                        SegmentedOption(MobileProxyMode.PROXY, "Proxy", SegmentTone.PROXY),
                    ),
                    selected = if (defaultAction == MobileProxyMode.PROXY) MobileProxyMode.PROXY else MobileProxyMode.DIRECT,
                    onSelect = { defaultAction = it },
                    compact = true,
                    modifier = Modifier.width(126.dp),
                )
            }
        }

        // Footer meta row (matches .rules-win-footer)
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 2.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TabularMonoText(
                text = stringResource(R.string.split_footer, selectedPackages.size),
                color = c.textTertiary,
                style = TextStyle(fontSize = 11.5.sp),
            )
            DesktopLinkButton(
                text = stringResource(R.string.split_restore_default),
                fontSize = 12f,
                onClick = {
                    selectedPackages = emptySet()
                    defaultAction = MobileProxyMode.DIRECT
                },
            )
        }
    }
}
