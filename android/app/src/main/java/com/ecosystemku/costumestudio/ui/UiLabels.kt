package com.ecosystemku.costumestudio.ui

import com.ecosystemku.costumestudio.model.DeformerInfo

private val EXACT_PART_LABELS = mapOf(
    "partcore" to "Pusat Karakter",
    "core" to "Pusat Karakter",
    "partupperbody" to "Baju / Badan Atas",
    "upperbody" to "Baju / Badan Atas",
    "partlowerbody" to "Rok / Badan Bawah",
    "lowerbody" to "Rok / Badan Bawah",
    "partbody" to "Badan",
    "body" to "Badan",
    "partfoot" to "Kaki",
    "foot" to "Kaki",
    "partfootr" to "Kaki Kiri Layar",
    "footr" to "Kaki Kiri Layar",
    "partfootl" to "Kaki Kanan Layar",
    "footl" to "Kaki Kanan Layar",
    "partleg" to "Kaki",
    "leg" to "Kaki",
    "partlegr" to "Kaki Kiri Layar",
    "legr" to "Kaki Kiri Layar",
    "partlegl" to "Kaki Kanan Layar",
    "legl" to "Kaki Kanan Layar",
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
    "parteyebrow" to "Alis",
    "eyebrow" to "Alis",
    "partmouth" to "Mulut",
    "mouth" to "Mulut",
    "parteyer" to "Mata Kiri Layar",
    "eyer" to "Mata Kiri Layar",
    "parteyel" to "Mata Kanan Layar",
    "eyel" to "Mata Kanan Layar",
    "partcheek" to "Pipi / Rona",
    "cheek" to "Pipi / Rona",
    "partexpression" to "Ekspresi (Air Mata / Keringat)",
    "expression" to "Ekspresi (Air Mata / Keringat)",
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
    "background" to "Latar Belakang",
    "partcustomcostume" to "Kostum Tambahan"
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
    "param_stretch" to "Peregangan Badan",
    "paramstretch" to "Peregangan Badan",
    "param_sholder_position" to "Angkat Bahu",
    "paramsholderposition" to "Angkat Bahu",
    "param_shoulder_position" to "Angkat Bahu",
    "paramshoulderposition" to "Angkat Bahu",
    "param_position_x" to "Geser Karakter Kiri-Kanan",
    "parampositionx" to "Geser Karakter Kiri-Kanan",
    "param_position_y" to "Geser Karakter Atas-Bawah",
    "parampositiony" to "Geser Karakter Atas-Bawah",
    "param_rotation_z" to "Putar Seluruh Karakter",
    "paramrotationz" to "Putar Seluruh Karakter",
    "param_shoulder_r_rotate" to "Bahu Kiri Layar",
    "paramshoulderr" to "Bahu Kiri Layar",
    "paramshoulderrrotate" to "Bahu Kiri Layar",
    "param_shoulder_l_rotate" to "Bahu Kanan Layar",
    "paramshoulderl" to "Bahu Kanan Layar",
    "paramshoulderlrotate" to "Bahu Kanan Layar",
    "param_arm_r_rotate" to "Siku Kiri Layar",
    "paramarmr" to "Siku Kiri Layar",
    "paramarmrrotate" to "Siku Kiri Layar",
    "param_arm_l_rotate" to "Siku Kanan Layar",
    "paramarml" to "Siku Kanan Layar",
    "paramarmlrotate" to "Siku Kanan Layar",
    "param_arm_r_order" to "Lapisan Lengan Kiri Layar",
    "paramarmrorder" to "Lapisan Lengan Kiri Layar",
    "param_arm_l_order" to "Lapisan Lengan Kanan Layar",
    "paramarmlorder" to "Lapisan Lengan Kanan Layar",
    "param_hand_r_rotate" to "Tangan Kiri Layar",
    "paramhandrrotate" to "Tangan Kiri Layar",
    "param_hand_r" to "Tangan Kiri Layar",
    "paramhandr" to "Tangan Kiri Layar",
    "param_hand_l_rotate" to "Tangan Kanan Layar",
    "paramhandlrotate" to "Tangan Kanan Layar",
    "param_hand_l" to "Tangan Kanan Layar",
    "paramhandl" to "Tangan Kanan Layar",
    "param_leg_r" to "Kaki Kiri Layar",
    "paramlegr" to "Kaki Kiri Layar",
    "param_leg_r_rotate" to "Kaki Kiri Layar",
    "paramlegrrotate" to "Kaki Kiri Layar",
    "param_leg_l" to "Kaki Kanan Layar",
    "paramlegl" to "Kaki Kanan Layar",
    "param_leg_l_rotate" to "Kaki Kanan Layar",
    "paramleglrotate" to "Kaki Kanan Layar",
    "param_knee_r" to "Lutut Kiri Layar",
    "paramkneer" to "Lutut Kiri Layar",
    "param_knee_l" to "Lutut Kanan Layar",
    "paramkneel" to "Lutut Kanan Layar",
    "param_foot_r" to "Telapak Kaki Kiri Layar",
    "paramfootr" to "Telapak Kaki Kiri Layar",
    "param_foot_l" to "Telapak Kaki Kanan Layar",
    "paramfootl" to "Telapak Kaki Kanan Layar",
    "param_eye_r_open" to "Kedip Mata Kiri Layar",
    "parameyeropen" to "Kedip Mata Kiri Layar",
    "param_eye_l_open" to "Kedip Mata Kanan Layar",
    "parameyelopen" to "Kedip Mata Kanan Layar",
    "param_eye_r_smile" to "Senyum Mata Kiri Layar",
    "parameyersmile" to "Senyum Mata Kiri Layar",
    "param_eye_l_smile" to "Senyum Mata Kanan Layar",
    "parameyelsmile" to "Senyum Mata Kanan Layar",
    "param_eye_form" to "Bentuk Mata",
    "parameyeform" to "Bentuk Mata",
    "param_eye_scale" to "Ukuran Mata",
    "parameyescale" to "Ukuran Mata",
    "param_eye_ball_x" to "Lirik Kiri-Kanan",
    "parameyeballx" to "Lirik Kiri-Kanan",
    "param_eye_ball_y" to "Lirik Atas-Bawah",
    "parameyebally" to "Lirik Atas-Bawah",
    "param_brow_r_y" to "Alis Kiri Layar (Naik-Turun)",
    "param_brow_l_y" to "Alis Kanan Layar (Naik-Turun)",
    "param_brow_r_x" to "Alis Kiri Layar (Kiri-Kanan)",
    "param_brow_l_x" to "Alis Kanan Layar (Kiri-Kanan)",
    "param_brow_r_angle" to "Kemiringan Alis Kiri Layar",
    "param_brow_l_angle" to "Kemiringan Alis Kanan Layar",
    "param_brow_r_form" to "Bentuk Alis Kiri Layar",
    "param_brow_l_form" to "Bentuk Alis Kanan Layar",
    "param_mouth_open_y" to "Buka Mulut",
    "parammouthopeny" to "Buka Mulut",
    "param_mouth_form" to "Bentuk Mulut",
    "param_mouth_form_01" to "Bentuk Mulut",
    "parammouthform" to "Bentuk Mulut",
    "parammouthform01" to "Bentuk Mulut",
    "param_mouth_pos_y" to "Posisi Mulut",
    "param_mouth_scale" to "Lebar Mulut",
    "param_mouth_scale_y" to "Tinggi Mulut",
    "param_cheek" to "Rona Pipi",
    "param_face_shadow" to "Bayangan Wajah",
    "param_face_change" to "Ganti Ekspresi Wajah",
    "param_hair_front" to "Goyang Poni",
    "paramhairfront" to "Goyang Poni",
    "param_hair_side" to "Goyang Rambut Samping",
    "paramhairside" to "Goyang Rambut Samping",
    "param_hair_back" to "Goyang Rambut Belakang",
    "param_hair_back_01" to "Goyang Rambut Belakang 1",
    "param_hair_back_02" to "Goyang Rambut Belakang 2",
    "paramhairback" to "Goyang Rambut Belakang",
    "param_fluffy" to "Goyangan Rambut",
    "paramfluffy" to "Goyangan Rambut",
    "param_upper_body_fluffy" to "Goyangan Baju Atas",
    "paramupperbodyfluffy" to "Goyangan Baju Atas",
    "param_lower_body_fluffy" to "Goyangan Rok / Bawah",
    "paramlowerbodyfluffy" to "Goyangan Rok / Bawah",
    "param_bast_shake" to "Goyangan Dada",
    "parambastshake" to "Goyangan Dada",
    "param_flour_shake" to "Goyangan Hiasan Rambut",
    "paramflourshake" to "Goyangan Hiasan Rambut",
    "param_neck_ribbon_shake" to "Goyangan Pita Leher",
    "paramneckribbonshake" to "Goyangan Pita Leher",
    "param_necklace_shake" to "Goyangan Kalung",
    "param_necklace_shake2" to "Goyangan Kalung 2",
    "param_necklace_shake3" to "Goyangan Kalung 3",
    "param_bustfrill_shake" to "Goyangan Renda Dada",
    "param_bustribbon_shake" to "Goyangan Pita Dada",
    "param_waistfrill_shake" to "Goyangan Renda Pinggang",
    "param_waistribbon_shake" to "Goyangan Pita Pinggang",
    "param_waistribbon_shake2" to "Goyangan Pita Pinggang 2",
    "param_skirt" to "Goyang Rok",
    "paramskirt" to "Goyang Rok",
    "param_sweat" to "Keringat",
    "param_sweat_move" to "Gerak Keringat"
)

private val WORD_TRANSLATIONS = mapOf(
    "upper" to "Atas",
    "lower" to "Bawah",
    "front" to "Depan",
    "back" to "Belakang",
    "side" to "Samping",
    "core" to "Pusat",
    "transform" to "Posisi Utama",
    "arm" to "Lengan",
    "hand" to "Tangan",
    "shoulder" to "Bahu",
    "sholder" to "Bahu",
    "elbow" to "Siku",
    "wrist" to "Pergelangan",
    "sleeve" to "Lengan Baju",
    "body" to "Badan",
    "chest" to "Dada",
    "bust" to "Dada",
    "bast" to "Dada",
    "torso" to "Badan",
    "waist" to "Pinggang",
    "head" to "Kepala",
    "face" to "Wajah",
    "hair" to "Rambut",
    "bangs" to "Poni",
    "neck" to "Leher",
    "necklace" to "Kalung",
    "eye" to "Mata",
    "eyeball" to "Bola Mata",
    "brow" to "Alis",
    "eyebrow" to "Alis",
    "mouth" to "Mulut",
    "nose" to "Hidung",
    "ear" to "Telinga",
    "cheek" to "Pipi",
    "tear" to "Air Mata",
    "sweat" to "Keringat",
    "expression" to "Ekspresi",
    "skirt" to "Rok",
    "frill" to "Renda",
    "shirt" to "Kemeja",
    "dress" to "Gaun",
    "cloth" to "Baju",
    "clothes" to "Baju",
    "ribbon" to "Pita",
    "collar" to "Kerah",
    "tie" to "Dasi",
    "leg" to "Kaki",
    "foot" to "Kaki",
    "thigh" to "Paha",
    "calf" to "Betis",
    "knee" to "Lutut",
    "ankle" to "Pergelangan Kaki",
    "shoe" to "Sepatu",
    "sock" to "Kaus Kaki",
    "stocking" to "Stoking",
    "legging" to "Legging",
    "hat" to "Topi",
    "acc" to "Aksesoris",
    "accessory" to "Aksesoris",
    "shadow" to "Bayangan",
    "shade" to "Bayangan",
    "highlight" to "Kilau",
    "base" to "Dasar",
    "skin" to "Kulit",
    "breath" to "Napas",
    "stretch" to "Regang",
    "fluffy" to "Goyangan",
    "shake" to "Goyang",
    "angle" to "Arah",
    "rotate" to "Putar",
    "rot" to "Putar",
    "warp" to "Lentur",
    "swing" to "Ayunan",
    "order" to "Urutan",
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

    // Dynamic hand-pose variant patterns (e.g. PARAM_HAND_R_05 -> Pose Tangan Kiri Layar 5)
    Regex("^param_?hand_?([rl])_?0*([0-9]+)$").matchEntire(lower)?.let { m ->
        val side = if (m.groupValues[1] == "r") "Kiri Layar" else "Kanan Layar"
        return "Pose Tangan $side ${m.groupValues[2]}"
    }
    Regex("^param_?cheek_?0*([0-9]+)$").matchEntire(lower)?.let { m ->
        return "Rona Pipi ${m.groupValues[1]}"
    }
    Regex("^param_?tear_?0*([0-9]+)(.*)$").matchEntire(lower)?.let { m ->
        val suffix = if (m.groupValues[2].contains("move")) " (Gerak)" else ""
        return "Air Mata ${m.groupValues[1]}$suffix"
    }

    return humanizeIdentifier(paramId, listOf("PARAM_", "Param_", "Param"))
}

fun friendlyDeformerKind(kind: String): String = when (kind.lowercase()) {
    "warp" -> "Lentur"
    "rotation" -> "Putar"
    "bone" -> "Tulang"
    else -> "Penggerak"
}

fun friendlyDeformerName(deformer: DeformerInfo): String {
    val rawLower = deformer.id.trim().lowercase()
    val paramCompact = deformer.boundParams.map { it.lowercase().replace(Regex("[^a-z0-9]"), "") }

    // Detect copy-pasted opposite-side IDs (e.g. `B_ARM_R_71` bound to `PARAM_SHOULDER_L_ROTATE`)
    val idSaysRight = rawLower.contains("_r_") || rawLower.endsWith("_r") || rawLower.contains("arm_r") || rawLower.contains("leg_r") || rawLower.contains("foot_r")
    val idSaysLeft = rawLower.contains("_l_") || rawLower.endsWith("_l") || rawLower.contains("arm_l") || rawLower.contains("leg_l") || rawLower.contains("foot_l")
    val paramsSayLeft = paramCompact.any {
        it.contains("shoulderl") || it.contains("arml") || it.contains("handl") || it.contains("legl") || it.contains("footl") || it.contains("kneel") || it.contains("thighl")
    }
    val paramsSayRight = paramCompact.any {
        it.contains("shoulderr") || it.contains("armr") || it.contains("handr") || it.contains("legr") || it.contains("footr") || it.contains("kneer") || it.contains("thighr")
    }
    val sideConflict = (idSaysRight && paramsSayLeft) || (idSaysLeft && paramsSayRight)

    val clean = humanizeIdentifier(
        deformer.id,
        listOf("Deformer_", "Deformer", "Rotation_", "Rotation", "Rot_", "Warp_", "Warp", "B_", "D_")
    )
    val looksGeneric = sideConflict ||
        clean.isBlank() ||
        clean.all { it.isDigit() || it == ' ' } ||
        rawLower.startsWith("warp") ||
        rawLower.startsWith("rotation") ||
        rawLower.startsWith("b_psd") ||
        rawLower.startsWith("b_core") ||
        rawLower.startsWith("b_transform") ||
        clean.startsWith("Art", ignoreCase = true) ||
        clean.startsWith("Deformer", ignoreCase = true)

    if (looksGeneric && deformer.boundParams.isNotEmpty()) {
        val primaryLabel = friendlyParamName(deformer.boundParams.first())
        return primaryLabel
    }
    return clean.ifBlank { "Bagian #${deformer.index + 1}" }
}

fun friendlyMotionName(fileName: String): String {
    val stem = fileName
        .substringAfterLast('/')
        .removeSuffix(".motion3.json")
        .removeSuffix(".json")
        .trim()
    val lower = stem.lowercase()
    val isExpr = lower.contains("expression") || lower.startsWith("20_")

    val numSuffix = Regex(".*_0*([1-9][0-9]*)$").find(lower)?.groupValues?.get(1)
    val sideSuffix = when {
        lower.endsWith("_l") -> " Kanan"
        lower.endsWith("_r") -> " Kiri"
        else -> ""
    }
    val tail = when {
        sideSuffix.isNotEmpty() -> sideSuffix
        numSuffix != null && numSuffix != "1" -> " $numSuffix"
        else -> ""
    }

    val base = when {
        lower.contains("wait") || lower.contains("idle") -> "Diam (Idle)"
        lower.contains("happy") -> "Senang"
        lower.contains("smile") -> "Senyum"
        lower.contains("appeal") -> "Pose Lucu"
        lower.contains("surprise") -> "Kaget"
        lower.contains("shame") -> "Malu"
        lower.contains("anger") || lower.contains("angry") -> "Marah"
        lower.contains("cry") -> "Menangis"
        lower.contains("sad") -> "Sedih"
        lower.contains("pride") -> "Bangga"
        lower.contains("serious") -> "Serius"
        lower.contains("doubt") -> "Ragu"
        lower.contains("puzzle") -> "Bingung"
        lower.contains("upset") -> "Kesal"
        lower.contains("navi") -> "Sapa"
        lower.contains("wave") -> "Lambaikan"
        lower.contains("nod") -> "Angguk"
        lower.contains("nervous") -> "Gugup"
        lower.contains("sleepy") -> "Mengantuk"
        lower.contains("bow") -> "Bungkuk"
        lower.contains("thinking") -> "Berpikir"
        lower.contains("explain") -> "Menjelaskan"
        lower.contains("bound_double") -> "Lompat 2x"
        lower.contains("bound_down") -> "Tunduk"
        lower.contains("bound") -> "Lompat"
        else -> humanizeIdentifier(stem, listOf("00_", "10_", "20_", "Expression_"))
    }
    val prefix = if (isExpr && !base.startsWith("Ekspresi")) "Ekspresi " else ""
    return "$prefix$base$tail".trim()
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
