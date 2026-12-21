package com.ecosystemku.costumestudio.data

import android.content.res.AssetManager
import com.ecosystemku.costumestudio.model.ParamInfo

data class RemMotionSpec(
    val group: String,
    val variantIndex: Int,
    val fileName: String
)

/**
 * Bundled Rem motion library and parameter maps ported from Rem-assistant
 * (`assets/live2d/characters/rem/Character.model3.json` and `stage.js`).
 */
object RemBuiltInMotions {

    const val ASSET_DIR = "rem_motions"

    private val ALL_HAND_PARAMS: List<String> = buildList {
        for (i in 1..11) {
            add("PARAM_HAND_R_%02d".format(i))
        }
        for (i in 1..11) {
            add("PARAM_HAND_L_%02d".format(i))
        }
    }

    val SPECS: List<RemMotionSpec> = listOf(
        RemMotionSpec("idle", 0, "00_Wait_01.motion3.json"),
        RemMotionSpec("idle", 1, "00_Wait_02.motion3.json"),
        RemMotionSpec("idle", 2, "00_Wait_03.motion3.json"),
        RemMotionSpec("happy", 0, "00_Happy_01.motion3.json"),
        RemMotionSpec("happy", 1, "00_Happy_02.motion3.json"),
        RemMotionSpec("sad", 0, "00_Sad_01.motion3.json"),
        RemMotionSpec("cry", 0, "00_Cry_01.motion3.json"),
        RemMotionSpec("angry", 0, "00_Anger_01.motion3.json"),
        RemMotionSpec("angry", 1, "00_Anger_02.motion3.json"),
        RemMotionSpec("surprise", 0, "00_Surprise_01.motion3.json"),
        RemMotionSpec("shame", 0, "00_Shame_01.motion3.json"),
        RemMotionSpec("shame", 1, "00_Shame_02.motion3.json"),
        RemMotionSpec("upset", 0, "00_Upset_01.motion3.json"),
        RemMotionSpec("serious", 0, "00_Serious_01.motion3.json"),
        RemMotionSpec("proud", 0, "00_Pride_01.motion3.json"),
        RemMotionSpec("doubt", 0, "00_Doubt_01.motion3.json"),
        RemMotionSpec("puzzle", 0, "00_Puzzle_01.motion3.json"),
        RemMotionSpec("appeal", 0, "00_Appeal_01.motion3.json"),
        RemMotionSpec("appeal", 1, "00_Appeal_02_L.motion3.json"),
        RemMotionSpec("appeal", 2, "00_Appeal_02_R.motion3.json"),
        RemMotionSpec("smile", 0, "00_Smile_01.motion3.json"),
        RemMotionSpec("navi", 0, "00_Navi_01.motion3.json"),
        RemMotionSpec("wave", 0, "00_Wave_01.motion3.json"),
        RemMotionSpec("nod", 0, "00_Nod_01.motion3.json"),
        RemMotionSpec("nervous", 0, "00_Nervous_01.motion3.json"),
        RemMotionSpec("sleepy", 0, "00_Sleepy_01.motion3.json"),
        RemMotionSpec("bow", 0, "00_Bow_01.motion3.json"),
        RemMotionSpec("thinking", 0, "00_Thinking_01.motion3.json"),
        RemMotionSpec("explain", 0, "00_Explain_01.motion3.json")
    )

    private val REM_FACE_MAP: Map<String, Map<String, Float>> = mapOf(
        "happy" to mapOf(
            "PARAM_MOUTH_FORM_01" to 1f, "PARAM_BROW_R_FORM" to 0f, "PARAM_BROW_L_FORM" to 0f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "smile" to mapOf(
            "PARAM_MOUTH_FORM_01" to 1f, "PARAM_BROW_R_FORM" to 1f, "PARAM_BROW_L_FORM" to 1f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 1f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "appeal" to mapOf(
            "PARAM_MOUTH_FORM_01" to 1f, "PARAM_BROW_R_FORM" to 0f, "PARAM_BROW_L_FORM" to 0f,
            "PARAM_EYE_R_SMILE" to 1f, "PARAM_EYE_L_SMILE" to 1f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "proud" to mapOf(
            "PARAM_MOUTH_FORM_01" to 0f, "PARAM_BROW_R_FORM" to 0f, "PARAM_BROW_L_FORM" to 0f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "shame" to mapOf(
            "PARAM_MOUTH_FORM_01" to -0.8f, "PARAM_BROW_R_FORM" to -0.8f, "PARAM_BROW_L_FORM" to -0.8f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 1f,
            "PARAM_CHEEK_01" to 1f, "PARAM_CHEEK_03" to 0.7f, "PARAM_TEAR_01" to 0f
        ),
        "sad" to mapOf(
            "PARAM_MOUTH_FORM_01" to -0.8f, "PARAM_BROW_R_FORM" to -0.5f, "PARAM_BROW_L_FORM" to -0.5f,
            "PARAM_EYE_R_SMILE" to -1f, "PARAM_EYE_L_SMILE" to -1f, "PARAM_EYE_FORM" to 1f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "cry" to mapOf(
            "PARAM_MOUTH_FORM_01" to -0.8f, "PARAM_BROW_R_FORM" to -0.5f, "PARAM_BROW_L_FORM" to -0.5f,
            "PARAM_EYE_R_SMILE" to -1f, "PARAM_EYE_L_SMILE" to -1f, "PARAM_EYE_FORM" to 1f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 1f
        ),
        "angry" to mapOf(
            "PARAM_MOUTH_FORM_01" to -1f, "PARAM_BROW_R_FORM" to -1f, "PARAM_BROW_L_FORM" to -1f,
            "PARAM_EYE_R_SMILE" to -0.7f, "PARAM_EYE_L_SMILE" to -0.7f, "PARAM_EYE_FORM" to -0.6f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "upset" to mapOf(
            "PARAM_MOUTH_FORM_01" to -2f, "PARAM_BROW_R_FORM" to -0.8f, "PARAM_BROW_L_FORM" to -0.8f,
            "PARAM_EYE_R_SMILE" to -0.5f, "PARAM_EYE_L_SMILE" to -0.5f, "PARAM_EYE_FORM" to 1f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "serious" to mapOf(
            "PARAM_MOUTH_FORM_01" to -0.6f, "PARAM_BROW_R_FORM" to -0.5f, "PARAM_BROW_L_FORM" to -0.5f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to -1f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "surprise" to mapOf(
            "PARAM_MOUTH_FORM_01" to -0.6f, "PARAM_BROW_R_FORM" to -0.7f, "PARAM_BROW_L_FORM" to -0.7f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "doubt" to mapOf(
            "PARAM_MOUTH_FORM_01" to -0.8f, "PARAM_BROW_R_FORM" to -0.5f, "PARAM_BROW_L_FORM" to -0.5f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "puzzle" to mapOf(
            "PARAM_MOUTH_FORM_01" to -0.5f, "PARAM_BROW_R_FORM" to -0.6f, "PARAM_BROW_L_FORM" to -0.6f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 1f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "navi" to mapOf(
            "PARAM_MOUTH_FORM_01" to 1f, "PARAM_BROW_R_FORM" to 0.8f, "PARAM_BROW_L_FORM" to 0.8f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "wave" to mapOf(
            "PARAM_MOUTH_FORM_01" to 1f, "PARAM_BROW_R_FORM" to 0.5f, "PARAM_BROW_L_FORM" to 0.5f,
            "PARAM_EYE_R_SMILE" to 0.7f, "PARAM_EYE_L_SMILE" to 0.7f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0.3f, "PARAM_TEAR_01" to 0f
        ),
        "nod" to mapOf(
            "PARAM_MOUTH_FORM_01" to 0.8f, "PARAM_BROW_R_FORM" to 0.4f, "PARAM_BROW_L_FORM" to 0.4f,
            "PARAM_EYE_R_SMILE" to 0.4f, "PARAM_EYE_L_SMILE" to 0.4f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "nervous" to mapOf(
            "PARAM_MOUTH_FORM_01" to -0.7f, "PARAM_BROW_R_FORM" to -0.7f, "PARAM_BROW_L_FORM" to -0.7f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 1f,
            "PARAM_CHEEK_01" to 0.8f, "PARAM_CHEEK_03" to 0.5f, "PARAM_TEAR_01" to 0f
        ),
        "sleepy" to mapOf(
            "PARAM_MOUTH_FORM_01" to -0.2f, "PARAM_BROW_R_FORM" to -0.3f, "PARAM_BROW_L_FORM" to -0.3f,
            "PARAM_EYE_R_SMILE" to -0.3f, "PARAM_EYE_L_SMILE" to -0.3f, "PARAM_EYE_FORM" to 0.5f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "bow" to mapOf(
            "PARAM_MOUTH_FORM_01" to 0.6f, "PARAM_BROW_R_FORM" to 0.3f, "PARAM_BROW_L_FORM" to 0.3f,
            "PARAM_EYE_R_SMILE" to 0.5f, "PARAM_EYE_L_SMILE" to 0.5f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "thinking" to mapOf(
            "PARAM_MOUTH_FORM_01" to 0.15f, "PARAM_BROW_R_FORM" to 0.2f, "PARAM_BROW_L_FORM" to 0.2f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "explain" to mapOf(
            "PARAM_MOUTH_FORM_01" to 0.7f, "PARAM_BROW_R_FORM" to 0.4f, "PARAM_BROW_L_FORM" to 0.4f,
            "PARAM_EYE_R_SMILE" to 0.2f, "PARAM_EYE_L_SMILE" to 0.2f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        ),
        "idle" to mapOf(
            "PARAM_MOUTH_FORM_01" to 0f, "PARAM_BROW_R_FORM" to 0f, "PARAM_BROW_L_FORM" to 0f,
            "PARAM_EYE_R_SMILE" to 0f, "PARAM_EYE_L_SMILE" to 0f, "PARAM_EYE_FORM" to 0f,
            "PARAM_CHEEK_01" to 0f, "PARAM_TEAR_01" to 0f
        )
    )

    private val REM_HAND_MAP: Map<String, List<Map<String, Float>>> = mapOf(
        "happy" to listOf(
            mapOf("PARAM_HAND_R_08" to 1f, "PARAM_HAND_L_01" to 1f),
            mapOf("PARAM_HAND_R_08" to 1f, "PARAM_HAND_L_08" to 1f)
        ),
        "sad" to listOf(mapOf("PARAM_HAND_R_08" to 1f, "PARAM_HAND_L_08" to 1f)),
        "cry" to listOf(mapOf("PARAM_HAND_R_08" to 1f, "PARAM_HAND_L_04" to 1f)),
        "angry" to listOf(
            mapOf("PARAM_HAND_R_07" to 1f, "PARAM_HAND_L_07" to 1f),
            mapOf("PARAM_HAND_R_07" to 1f, "PARAM_HAND_L_07" to 1f)
        ),
        "surprise" to listOf(mapOf("PARAM_HAND_R_04" to 1f, "PARAM_HAND_L_04" to 1f)),
        "shame" to listOf(
            mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_05" to 1f),
            mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_05" to 1f)
        ),
        "upset" to listOf(mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_07" to 1f)),
        "serious" to listOf(mapOf("PARAM_HAND_R_04" to 1f, "PARAM_HAND_L_04" to 1f)),
        "proud" to listOf(mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_01" to 1f)),
        "doubt" to listOf(mapOf("PARAM_HAND_R_07" to 1f, "PARAM_HAND_L_07" to 1f)),
        "puzzle" to listOf(mapOf("PARAM_HAND_R_08" to 1f, "PARAM_HAND_L_01" to 1f)),
        "appeal" to listOf(
            mapOf("PARAM_HAND_R_04" to 1f, "PARAM_HAND_L_04" to 1f),
            mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_05" to 1f),
            mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_05" to 1f)
        ),
        "smile" to listOf(mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_07" to 1f)),
        "navi" to listOf(mapOf("PARAM_HAND_R_02" to 1f, "PARAM_HAND_L_07" to 1f)),
        "wave" to listOf(mapOf("PARAM_HAND_R_03" to 1f, "PARAM_HAND_L_05" to 1f)),
        "nod" to listOf(mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_07" to 1f)),
        "nervous" to listOf(mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_05" to 1f)),
        "sleepy" to listOf(mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_05" to 1f)),
        "bow" to listOf(mapOf("PARAM_HAND_R_04" to 1f, "PARAM_HAND_L_04" to 1f)),
        "thinking" to listOf(mapOf("PARAM_HAND_R_08" to 1f, "PARAM_HAND_L_05" to 1f)),
        "explain" to listOf(mapOf("PARAM_HAND_R_04" to 1f, "PARAM_HAND_L_07" to 1f)),
        "idle" to listOf(
            mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_07" to 1f),
            mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_05" to 1f),
            mapOf("PARAM_HAND_R_05" to 1f, "PARAM_HAND_L_07" to 1f)
        )
    )

    private val REM_ARM_ORDER_MAP: Map<String, List<Pair<Float, Float>>> = mapOf(
        "happy" to listOf(1f to 1f, 1f to 1f),
        "sad" to listOf(1f to 1f),
        "cry" to listOf(1f to 1f),
        "angry" to listOf(0f to 0f, 1f to 1f),
        "surprise" to listOf(1f to 1f),
        "shame" to listOf(1f to 1f, 1f to 1f),
        "upset" to listOf(1f to 0f),
        "serious" to listOf(1f to 1f),
        "proud" to listOf(1f to 1f),
        "doubt" to listOf(1f to 1f),
        "puzzle" to listOf(1f to 1f),
        "appeal" to listOf(1f to 1f, 1f to 1f, 1f to 1f),
        "smile" to listOf(1f to 1f),
        "navi" to listOf(1f to 1f),
        "wave" to listOf(1f to 1f),
        "nod" to listOf(1f to 1f),
        "nervous" to listOf(1f to 1f),
        "sleepy" to listOf(1f to 1f),
        "bow" to listOf(1f to 1f),
        "thinking" to listOf(1f to 1f),
        "explain" to listOf(1f to 1f),
        "idle" to listOf(1f to 1f, 1f to 1f, 1f to 1f)
    )

    fun buildStaticParams(group: String, variantIndex: Int): Map<String, Float> {
        val out = LinkedHashMap<String, Float>()
        REM_FACE_MAP[group]?.let { out.putAll(it) }
        val handList = REM_HAND_MAP[group]
        if (!handList.isNullOrEmpty()) {
            for (hp in ALL_HAND_PARAMS) {
                out[hp] = 0f
            }
            val handMap = handList[variantIndex.coerceIn(0, handList.lastIndex)]
            out.putAll(handMap)
        }
        val orderList = REM_ARM_ORDER_MAP[group]
        if (!orderList.isNullOrEmpty()) {
            val (armR, armL) = orderList[variantIndex.coerceIn(0, orderList.lastIndex)]
            out["PARAM_ARM_R_ORDER"] = armR
            out["PARAM_ARM_L_ORDER"] = armL
        }
        return out
    }

    fun loadFromAssets(assets: AssetManager): List<MotionClip> {
        val loaded = mutableListOf<MotionClip>()
        for (spec in SPECS) {
            val raw = runCatching {
                assets.open("$ASSET_DIR/${spec.fileName}").bufferedReader(Charsets.UTF_8).use {
                    it.readText()
                }
            }.getOrNull() ?: continue
            val parsed = MotionClipLoader.parseMotionJson(spec.fileName, raw) ?: continue
            loaded.add(
                parsed.copy(
                    staticParams = buildStaticParams(spec.group, spec.variantIndex)
                )
            )
        }
        return loaded.sortedWith(
            compareBy<MotionClip>(
                { !it.isIdle },
                { it.isExpressionOnly },
                { it.label.lowercase() }
            )
        )
    }

    fun matchesModel(clips: List<MotionClip>, parameters: List<ParamInfo>): Boolean {
        if (clips.isEmpty() || parameters.isEmpty()) return false
        val modelParamIds = parameters.mapTo(HashSet(parameters.size)) { it.id }
        val matched = HashSet<String>()
        for (clip in clips) {
            for (pid in clip.curves.keys) {
                if (pid in modelParamIds) {
                    matched.add(pid)
                    if (matched.size >= 3) return true
                }
            }
        }
        return false
    }
}
