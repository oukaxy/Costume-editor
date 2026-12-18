package com.ecosystemku.costumestudio.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.ErrorOutline
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.ecosystemku.costumestudio.ai.AiProviderConfig
import com.ecosystemku.costumestudio.ai.AiProviderSettings
import com.ecosystemku.costumestudio.ai.AiProviderType
import com.ecosystemku.costumestudio.ai.previewResolvedEndpointUrl
import kotlinx.coroutines.launch

@Composable
fun AiProviderSettingsDialog(
    initialSettings: AiProviderSettings,
    onTestConnection: suspend (AiProviderConfig) -> Result<String>,
    onSave: (AiProviderSettings) -> Unit,
    onDismiss: () -> Unit
) {
    var draftSettings by remember(initialSettings) { mutableStateOf(initialSettings) }
    var showApiKey by remember { mutableStateOf(false) }
    var isTesting by remember { mutableStateOf(false) }
    var testMessage by remember { mutableStateOf<String?>(null) }
    var testSuccess by remember { mutableStateOf<Boolean?>(null) }
    val scope = rememberCoroutineScope()

    val currentConfig = draftSettings.activeConfig
    val resolvedEndpoint = remember(currentConfig.providerType, currentConfig.baseUrl, currentConfig.model) {
        previewResolvedEndpointUrl(currentConfig)
    }

    fun updateCurrent(transform: (AiProviderConfig) -> AiProviderConfig) {
        draftSettings = draftSettings.withUpdated(transform(currentConfig))
        testMessage = null
        testSuccess = null
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            shape = RoundedCornerShape(20.dp),
            tonalElevation = 6.dp,
            modifier = Modifier.fillMaxWidth(0.94f)
        ) {
            Column(
                verticalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp)
            ) {
                Text(
                    "Pengaturan Provider AI",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    "Pilih format API dari penyedia pihak ketiga kamu (Gemini atau OpenAI-Compatible). API key hanya disimpan di HP ini.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                // Provider type selector
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    AiProviderType.entries.forEach { type ->
                        FilterChip(
                            selected = draftSettings.activeType == type,
                            onClick = {
                                draftSettings = draftSettings.copy(activeType = type)
                                testMessage = null
                                testSuccess = null
                            },
                            label = { Text(type.label) },
                            modifier = Modifier.weight(1f)
                        )
                    }
                }

                // Base URL
                OutlinedTextField(
                    value = currentConfig.baseUrl,
                    onValueChange = { url -> updateCurrent { it.copy(baseUrl = url) } },
                    label = { Text("Base URL") },
                    placeholder = { Text(currentConfig.providerType.defaultBaseUrl) },
                    singleLine = true,
                    trailingIcon = {
                        IconButton(
                            onClick = {
                                updateCurrent { it.copy(baseUrl = it.providerType.defaultBaseUrl) }
                            }
                        ) {
                            Icon(Icons.Default.RestartAlt, contentDescription = "Reset URL Bawaan")
                        }
                    },
                    modifier = Modifier.fillMaxWidth()
                )
                if (resolvedEndpoint.isNotEmpty()) {
                    Text(
                        "Endpoint: $resolvedEndpoint",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis
                    )
                }

                // API Key
                OutlinedTextField(
                    value = currentConfig.apiKey,
                    onValueChange = { key -> updateCurrent { it.copy(apiKey = key) } },
                    label = { Text("API Key") },
                    placeholder = { Text("Tempel API key di sini") },
                    singleLine = true,
                    visualTransformation = if (showApiKey) {
                        VisualTransformation.None
                    } else {
                        PasswordVisualTransformation()
                    },
                    trailingIcon = {
                        IconButton(onClick = { showApiKey = !showApiKey }) {
                            Icon(
                                if (showApiKey) Icons.Default.VisibilityOff else Icons.Default.Visibility,
                                contentDescription = if (showApiKey) "Sembunyikan API Key" else "Tampilkan API Key"
                            )
                        }
                    },
                    modifier = Modifier.fillMaxWidth()
                )

                // Model name + quick suggestions
                OutlinedTextField(
                    value = currentConfig.model,
                    onValueChange = { m -> updateCurrent { it.copy(model = m) } },
                    label = { Text("Nama Model (harus dukung gambar / Vision)") },
                    placeholder = { Text(currentConfig.providerType.defaultModel) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )

                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    currentConfig.providerType.suggestedModels.forEach { presetModel ->
                        FilterChip(
                            selected = currentConfig.model.trim() == presetModel,
                            onClick = { updateCurrent { it.copy(model = presetModel) } },
                            label = { Text(presetModel, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }

                // Live connection test status
                if (testMessage != null) {
                    val ok = testSuccess == true
                    Surface(
                        color = if (ok) {
                            MaterialTheme.colorScheme.primaryContainer
                        } else {
                            MaterialTheme.colorScheme.errorContainer
                        },
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.padding(10.dp)
                        ) {
                            Icon(
                                if (ok) Icons.Default.CheckCircle else Icons.Default.ErrorOutline,
                                contentDescription = null,
                                tint = if (ok) {
                                    MaterialTheme.colorScheme.onPrimaryContainer
                                } else {
                                    MaterialTheme.colorScheme.onErrorContainer
                                },
                                modifier = Modifier.size(18.dp)
                            )
                            Text(
                                text = testMessage.orEmpty(),
                                style = MaterialTheme.typography.bodySmall,
                                color = if (ok) {
                                    MaterialTheme.colorScheme.onPrimaryContainer
                                } else {
                                    MaterialTheme.colorScheme.onErrorContainer
                                }
                            )
                        }
                    }
                }

                Spacer(Modifier.height(2.dp))

                Row(
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    OutlinedButton(
                        enabled = !isTesting && currentConfig.isConfigured,
                        onClick = {
                            isTesting = true
                            testMessage = null
                            testSuccess = null
                            scope.launch {
                                val res = onTestConnection(currentConfig)
                                isTesting = false
                                res.fold(
                                    onSuccess = { msg ->
                                        testSuccess = true
                                        testMessage = msg
                                    },
                                    onFailure = { err ->
                                        testSuccess = false
                                        testMessage = err.message ?: "Tes koneksi gagal."
                                    }
                                )
                            }
                        }
                    ) {
                        if (isTesting) {
                            CircularProgressIndicator(
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(16.dp)
                            )
                            Spacer(Modifier.width(6.dp))
                            Text("Menguji...")
                        } else {
                            Text("Tes Koneksi")
                        }
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        TextButton(onClick = onDismiss) {
                            Text("Batal")
                        }
                        Button(
                            enabled = currentConfig.isConfigured && !isTesting,
                            onClick = { onSave(draftSettings) }
                        ) {
                            Text("Simpan")
                        }
                    }
                }
            }
        }
    }
}
