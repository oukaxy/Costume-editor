package com.ecosystemku.costumestudio.ui.tabs

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.filled.Verified
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.ecosystemku.costumestudio.data.MotionClip
import com.ecosystemku.costumestudio.model.ParamInfo
import java.util.Locale

private data class SliderSpec(
    val label: String,
    val candidates: List<String>
)

private val CORE_TEST_SLIDERS = listOf(
    SliderSpec("Kepala Kiri-Kanan", listOf("PARAM_ANGLE_X", "ParamAngleX")),
    SliderSpec("Kepala Atas-Bawah", listOf("PARAM_ANGLE_Y", "ParamAngleY")),
    SliderSpec("Kepala Miring", listOf("PARAM_ANGLE_Z", "ParamAngleZ")),
    SliderSpec("Badan Kiri-Kanan", listOf("PARAM_BODY_ANGLE_X", "ParamBodyAngleX")),
    SliderSpec("Badan Atas-Bawah", listOf("PARAM_BODY_ANGLE_Y", "ParamBodyAngleY")),
    SliderSpec("Badan Miring", listOf("PARAM_BODY_ANGLE_Z", "ParamBodyAngleZ")),
    SliderSpec("Napas", listOf("PARAM_BREATH", "ParamBreath")),
    SliderSpec("Angkat Bahu", listOf("PARAM_SHOLDER_POSITION", "PARAM_SHOULDER_POSITION", "ParamShoulderY")),
    SliderSpec("Bahu Kiri Layar", listOf("PARAM_SHOULDER_R_ROTATE", "ParamShoulderR")),
    SliderSpec("Bahu Kanan Layar", listOf("PARAM_SHOULDER_L_ROTATE", "ParamShoulderL")),
    SliderSpec("Siku Kiri Layar", listOf("PARAM_ARM_R_ROTATE", "ParamArmR", "ParamArmRRotate")),
    SliderSpec("Siku Kanan Layar", listOf("PARAM_ARM_L_ROTATE", "ParamArmL", "ParamArmLRotate")),
    SliderSpec("Tangan Kiri Layar", listOf("PARAM_HAND_R_ROTATE", "ParamHandR", "ParamHandRRotate")),
    SliderSpec("Tangan Kanan Layar", listOf("PARAM_HAND_L_ROTATE", "ParamHandL", "ParamHandLRotate")),
    SliderSpec("Lapisan Lengan Kiri Layar", listOf("PARAM_ARM_R_ORDER", "ParamArmROrder")),
    SliderSpec("Lapisan Lengan Kanan Layar", listOf("PARAM_ARM_L_ORDER", "ParamArmLOrder"))
)

@Composable
fun MotionTestTab(
    parameters: List<ParamInfo>,
    paramValues: Map<String, Float>,
    motions: List<MotionClip>,
    activeMotionId: String?,
    isPreviewPlaying: Boolean,
    onToggleMotion: (String) -> Unit,
    onParamChange: (String, Float) -> Unit,
    onResetPose: () -> Unit,
    onValidateWebView: () -> Unit
) {
    val activeSliders = remember(parameters) {
        val byId = parameters.associateBy { it.id }
        val byLower = parameters.associateBy { it.id.lowercase() }
        CORE_TEST_SLIDERS.mapNotNull { spec ->
            val found = spec.candidates.firstNotNullOfOrNull { c ->
                byId[c] ?: byLower[c.lowercase()]
            }
            found?.let { spec.label to it }
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp)
        ) {
            OutlinedButton(
                onClick = onResetPose,
                modifier = Modifier.weight(1f)
            ) {
                Icon(Icons.Default.RestartAlt, contentDescription = null)
                Spacer(Modifier.width(6.dp))
                Text("Pose Awal")
            }
            Button(
                onClick = onValidateWebView,
                modifier = Modifier.weight(1f)
            ) {
                Icon(Icons.Default.Verified, contentDescription = null)
                Spacer(Modifier.width(6.dp))
                Text("Cek Hasil Akhir")
            }
        }

        if (motions.isNotEmpty()) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 12.dp, vertical = 2.dp)
            ) {
                motions.forEach { clip ->
                    val isSelected = activeMotionId == clip.id
                    val isPlaying = isSelected && isPreviewPlaying
                    FilterChip(
                        selected = isSelected,
                        onClick = { onToggleMotion(clip.id) },
                        leadingIcon = {
                            Icon(
                                if (isPlaying) Icons.Default.Stop else Icons.Default.PlayArrow,
                                contentDescription = null,
                                modifier = Modifier.size(16.dp)
                            )
                        },
                        label = {
                            Text(
                                if (isSelected && !isPlaying) "${clip.label} (Jeda)" else clip.label,
                                style = MaterialTheme.typography.labelSmall
                            )
                        }
                    )
                }
            }
        }

        LazyColumn(
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 4.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
            modifier = Modifier.fillMaxSize()
        ) {
            items(activeSliders, key = { it.second.id }) { (label, param) ->
                val cur = paramValues[param.id] ?: param.default
                Column(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        horizontalArrangement = Arrangement.SpaceBetween,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(label, style = MaterialTheme.typography.bodySmall)
                        Text(
                            String.format(Locale.US, "%.1f", cur),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }
                    Slider(
                        value = cur.coerceIn(param.min, param.max),
                        onValueChange = { onParamChange(param.id, it) },
                        valueRange = param.min..param.max
                    )
                }
            }
        }
    }
}
