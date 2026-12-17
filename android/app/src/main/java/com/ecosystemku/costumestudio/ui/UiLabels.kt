package com.ecosystemku.costumestudio.ui

import com.ecosystemku.costumestudio.model.DeformerInfo

private val EXACT_PART_LABELS = mapOf(
    "partupperbody" to "Baju / Badan Atas",
    "upperbody" to "Baju / Badan Atas",
    "partlowerbody" to "Rok / Badan Bawah",
    "lowerbody" to "Rok / Badan Bawah",
    "partbody" to "Badan",
    "body" to "Badan",
    "partarmr" to "Lengan Kiri Layar",
    "armr" to "Lengan Kiri Layar",
    "partarml" to "Lengan Kanan Layar",
    "arml" to "Lengan Kanan Layar",
    "parthandr" to "Tangan Kiri Layar",
    "handr" to "Tangan Kiri Layar",
    "parthandl" to "Tangan Kanan Layar",
    "handl" to "Tangan Kanan Layar",
    "partshoulderr" to "Bahu Kiri Layar",
    "shoulderr" to "Bahu Kiri Layar",
    "partshoulderl" to "Bahu Kanan Layar",
    "shoulderl" to "Bahu Kanan Layar",
    "parthead" to "Kepala & Wajah",
    "head" to "Kepala & Wajah",
    "partface" to "Wajah",
    "face" to "Wajah",
    "partfronthair" to "Poni / Rambut Depan",
    "fronthair" to "Poni / Rambut Depan",
    "partsidehair" to "Rambut Samping",
    "sidehair" to "Rambut Samping",
    "partbackhair" to "Rambut Belakang",
    "backhair" to "Rambut Belakang",
    "parthair" to "Rambut",
    "hair" to "Rambut",
    "partneck" to "Leher",
    "neck" to "Leher",
    "partskirtr" to "Rok",
    "partskirt" to "Rok",
    "skirt" to "Rok",
    "partribbon" to "Pita",
    "ribbon" to "Pita",
    "partbg" to "Latar Belakang",
    "background" to "Latar Belakang"
)

private val EXACT_PARAM_LABELS = mapOf(
    "param_angle_x" to "Kepala Kiri-Kanan",
    "paramanglex" to "Kepala Kiri-Kanan",
    "param_angle_y" to "Kepala Atas-Bawah",
    "paramangley" to "Kepala Atas-Bawah",
    "param_angle_z" to "Kepala Miring",
    "paramanglez" to "Kepala Miring",
    "param_body_angle_x" to "Badan Kiri-Kanan",
    "parambodyanglex" to "Badan Kiri-Kanan",
    "param_body_angle_y" to "Badan Atas-Bawah",
    "parambodyangley" to "Badan Atas-Bawah",
    "param_body_angle_z" to "Badan Miring",
    "parambodyanglez" to "Badan Miring",
    "param_breath" to "Napas",
    "parambreath" to "Napas",
    "param_shoulder_r_rotate" to "Bahu Kiri Layar",
    "paramshoulderr" to "Bahu Kiri Layar",
    "param_shoulder_l_rotate" to "Bahu Kanan Layar",
    "paramshoulderl" to "Bahu Kanan Layar",
    "param_arm_r_rotate" to "Siku Kiri Layar",
    "paramarmr" to "Siku Kiri Layar",
    "paramarmrrotate" to "Siku Kiri Layar",
    "param_arm_l_rotate" to "Siku Kanan Layar",
    "paramarml" to "Siku Kanan Layar",
    "paramarmlrotate" to "Siku Kanan Layar",
    "param_hand_r" to "Tangan Kiri Layar",
    "paramhandr" to "Tangan Kiri Layar",
    "param_hand_l" to "Tangan Kanan Layar",
    "paramhandl" to "Tangan Kanan Layar",
    "param_eye_r_open" to "Kedip Mata Kiri Layar",
    "parameyeropen" to "Kedip Mata Kiri Layar",
    "param_eye_l_open" to "Kedip Mata Kanan Layar",
    "parameyelopen" to "Kedip Mata Kanan Layar",
    "param_eye_r_smile" to "Senyum Mata Kiri Layar",
    "param_eye_l_smile" to "Senyum Mata Kanan Layar",
    "param_eye_ball_x" to "Lirik Kiri-Kanan",
    "parameyeballx" to "Lirik Kiri-Kanan",
    "param_eye_ball_y" to "Lirik Atas-Bawah",
    "parameyebally" to "Lirik Atas-Bawah",
    "param_brow_r_y" to "Alis Kiri Layar",
    "param_brow_l_y" to "Alis Kanan Layar",
    "param_mouth_open_y" to "Buka Mulut",
    "parammouthopeny" to "Buka Mulut",
    "param_mouth_form" to "Bentuk Mulut",
    "parammouthform" to "Bentuk Mulut",
    "param_cheek" to "Rona Pipi",
    "param_hair_front" to "Goyang Poni",
    "paramhairfront" to "Goyang Poni",
    "param_hair_side" to "Goyang Rambut Samping",
    "paramhairside" to "Goyang Rambut Samping",
    "param_hair_back" to "Goyang Rambut Belakang",
    "paramhairback" to "Goyang Rambut Belakang",
    "param_skirt" to "Goyang Rok",
    "paramskirt" to "Goyang Rok"
)

private val WORD_TRANSLATIONS = mapOf(
    "upper" to "Atas",
    "lower" to "Bawah",
    "front" to "Depan",
    "back" to "Belakang",
    "side" to "Samping",
    "arm" to "Lengan",
    "hand" to "Tangan",
    "shoulder" to "Bahu",
    "elbow" to "Siku",
    "wrist" to "Pergelangan",
    "sleeve" to "Lengan Baju",
    "body" to "Badan",
    "chest" to "Dada",
    "torso" to "Badan",
    "waist" to "Pinggang",
    "head" to "Kepala",
    "face" to "Wajah",
    "hair" to "Rambut",
    "bangs" to "Poni",
    "neck" to "Leher",
    "eye" to "Mata",
    "eyeball" to "Bola Mata",
    "brow" to "Alis",
    "mouth" to "Mulut",
    "nose" to "Hidung",
    "ear" to "Telinga",
    "cheek" to "Pipi",
    "skirt" to "Rok",
    "shirt" to "Kemeja",
    "dress" to "Gaun",
    "cloth" to "Baju",
    "clothes" to "Baju",
    "ribbon" to "Pita",
    "collar" to "Kerah",
    "tie" to "Dasi",
    "leg" to "Kaki",
    "shoe" to "Sepatu",
    "sock" to "Kaus Kaki",
    "hat" to "Topi",
    "acc" to "Aksesoris",
    "accessory" to "Aksesoris",
    "shadow" to "Bayangan",
    "shade" to "Bayangan",
    "highlight" to "Kilau",
    "base" to "Dasar",
    "skin" to "Kulit",
    "breath" to "Napas",
    "angle" to "Arah",
    "rotate" to "Putar",
    "rot" to "Putar",
    "warp" to "Lentur",
    "swing" to "Ayunan",
    "open" to "Buka",
    "smile" to "Senyum",
    "r" to "Kiri Layar",
    "l" to "Kanan Layar",
    "right" to "Kiri Layar",
    "left" to "Kanan Layar"
)

fun friendlyPartName(partId: String): String {
    val cleanKey = partId.trim().lowercase().replace(Regex("[^a-z0-9]"), "")
    EXACT_PART_LABELS[cleanKey]?.let { return it }
    return humanizeIdentifier(partId, listOf("Part_", "Part", "ArtMesh_", "ArtMesh", "D_"))
}

fun friendlyMeshName(meshId: String): String {
    val cleanKey = meshId.trim().lowercase().replace(Regex("[^a-z0-9]"), "")
    EXACT_PART_LABELS[cleanKey]?.let { return it }
    return humanizeIdentifier(meshId, listOf("ArtMesh_", "ArtMesh", "Mesh_", "Mesh", "D_"))
}

fun friendlyParamName(paramId: String): String {
    val lower = paramId.trim().lowercase()
    EXACT_PARAM_LABELS[lower]?.let { return it }
    val compact = lower.replace(Regex("[^a-z0-9]"), "")
    EXACT_PARAM_LABELS[compact]?.let { return it }
    return humanizeIdentifier(paramId, listOf("PARAM_", "Param_", "Param"))
}

fun friendlyDeformerKind(kind: String): String = when (kind.lowercase()) {
    "warp" -> "Lentur"
    "rotation" -> "Putar"
    "bone" -> "Tulang"
    else -> "Penggerak"
}

fun friendlyDeformerName(deformer: DeformerInfo): String {
    val clean = humanizeIdentifier(
        deformer.id,
        listOf("Deformer_", "Deformer", "Rotation_", "Rotation", "Rot_", "Warp_", "D_")
    )
    val looksGeneric = clean.isBlank() ||
        clean.all { it.isDigit() || it == ' ' } ||
        clean.startsWith("Art", ignoreCase = true) ||
        clean.startsWith("Deformer", ignoreCase = true)
    return if (looksGeneric && deformer.boundParams.isNotEmpty()) {
        "Gerakan ${friendlyParamName(deformer.boundParams.first())}"
    } else {
        clean.ifBlank { "Bagian #${deformer.index + 1}" }
    }
}

private fun humanizeIdentifier(raw: String, prefixes: List<String>): String {
    var s = raw.trim()
    for (prefix in prefixes) {
        if (s.startsWith(prefix, ignoreCase = true) && s.length > prefix.length) {
            s = s.substring(prefix.length)
            break
        }
    }
    val spaced = s
        .replace(Regex("([a-z0-9])([A-Z])"), "$1 $2")
        .replace(Regex("([A-Z]+)([A-Z][a-z])"), "$1 $2")
        .replace('_', ' ')
        .replace('-', ' ')
        .trim()
    if (spaced.isBlank()) return raw

    val tokens = spaced.split(Regex("\\s+")).filter { it.isNotBlank() }
    val translated = tokens.map { token ->
        val lower = token.lowercase()
        WORD_TRANSLATIONS[lower] ?: token.replaceFirstChar { c ->
            if (c.isLowerCase()) c.titlecase() else c.toString()
        }
    }
    return translated.joinToString(" ")
}
