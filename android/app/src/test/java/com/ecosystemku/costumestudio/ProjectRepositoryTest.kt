package com.ecosystemku.costumestudio

import com.ecosystemku.costumestudio.core.FramePacketDecoder
import com.ecosystemku.costumestudio.data.ProjectRepository
import com.ecosystemku.costumestudio.model.AttachTarget
import com.ecosystemku.costumestudio.model.CostumeItem
import com.ecosystemku.costumestudio.model.CostumeProject
import com.ecosystemku.costumestudio.model.DrawAnchorSide
import com.ecosystemku.costumestudio.model.DrawOrderAnchor
import com.ecosystemku.costumestudio.model.ItemTransform
import com.ecosystemku.costumestudio.model.MeshPreset
import com.ecosystemku.costumestudio.model.PhysicsSwayPreset
import com.ecosystemku.costumestudio.ui.NormalizedCropRect
import com.ecosystemku.costumestudio.ui.computeAutoTrimNormalizedFromArgb
import com.ecosystemku.costumestudio.ui.computeAutoZoomViewRect
import com.ecosystemku.costumestudio.ui.computePixelCropRect
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.file.Files
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

class ProjectRepositoryTest {

    @Test
    fun zipSlipEntryIsRejected() {
        val baos = ByteArrayOutputStream()
        ZipOutputStream(baos).use { zos ->
            zos.putNextEntry(ZipEntry("../../evil.txt"))
            zos.write("pwn".toByteArray())
            zos.closeEntry()
        }
        val tmpDir = Files.createTempDirectory("zip_slip_test").toFile()
        try {
            var thrown = false
            try {
                ProjectRepository.extractZipSafely(ByteArrayInputStream(baos.toByteArray()), tmpDir)
            } catch (_: SecurityException) {
                thrown = true
            }
            assertTrue("Expected SecurityException for Zip-Slip entry", thrown)
        } finally {
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun createSaveDuplicateAndDeleteProjectRoundtrip() {
        val baos = ByteArrayOutputStream()
        ZipOutputStream(baos).use { zos ->
            zos.putNextEntry(ZipEntry("rem_sample/Character.model3.json"))
            zos.write("{\"Version\":3}".toByteArray())
            zos.closeEntry()
            zos.putNextEntry(ZipEntry("rem_sample/Character.moc3"))
            zos.write(byteArrayOf(0x4D, 0x4F, 0x43, 0x33))
            zos.closeEntry()
        }
        val tmpRoot = Files.createTempDirectory("proj_repo_test").toFile()
        try {
            val repo = ProjectRepository(tmpRoot)
            val created = repo.createProjectFromZip("Hoodie Rem", ByteArrayInputStream(baos.toByteArray()))
                .getOrThrow()
            assertEquals("Hoodie Rem", created.name)

            val item = CostumeItem(
                id = "hat_1",
                name = "Topi",
                sourcePngPath = "${repo.itemsDir(created.id).absolutePath}/hat.png",
                transform = ItemTransform(centerX = 12f, centerY = 900f),
                attachTarget = AttachTarget.HEAD
            )
            repo.saveProject(created.copy(customItems = listOf(item)))

            val list = repo.listProjects()
            assertEquals(1, list.size)
            assertEquals(1, list.first().customItems.size)

            val dup = repo.duplicateProject(created.id, "Hoodie Rem Copy")
            assertNotNull(dup)
            assertEquals(2, repo.listProjects().size)
            assertTrue(dup!!.customItems.first().sourcePngPath.contains(dup.id))

            repo.deleteProject(created.id)
            assertEquals(1, repo.listProjects().size)
        } finally {
            tmpRoot.deleteRecursively()
        }
    }

    @Test
    fun parseFramePacketDecodesBinaryLayout() {
        val buf = ByteBuffer.allocate(20 + 28 + 16 + 16 + 6).order(ByteOrder.LITTLE_ENDIAN)
        buf.putFloat(3000f)
        buf.putFloat(4500f)
        buf.putFloat(1f)
        buf.putInt(1) // 1 drawable
        buf.putInt(0) // 0 masks

        // drawable 0
        buf.putInt(7) // meshIndex
        buf.putInt(1) // textureIndex
        buf.putInt(4) // flags
        buf.putFloat(0.85f) // opacity
        buf.putInt(2) // vertexCount
        buf.putInt(3) // indexCount
        buf.putInt(0) // maskCount
        // 2 vertices xy
        buf.putFloat(10f); buf.putFloat(20f)
        buf.putFloat(30f); buf.putFloat(40f)
        // 2 vertices uv
        buf.putFloat(0.1f); buf.putFloat(0.9f)
        buf.putFloat(0.5f); buf.putFloat(0.2f)
        // 3 indices
        buf.putShort(0); buf.putShort(1); buf.putShort(0)

        val packet = FramePacketDecoder.parse(buf.array())
        assertNotNull(packet)
        assertEquals(3000f, packet!!.canvasWidth, 0.001f)
        assertEquals(1, packet.drawables.size)
        assertEquals(7, packet.drawables[0].meshIndex)
        assertEquals(1, packet.drawables[0].textureIndex)
        assertEquals(0.85f, packet.drawables[0].opacity, 0.001f)
        assertEquals(30f, packet.drawables[0].positionsXy[2], 0.001f)
    }

    @Test
    fun flattenedTextureInZipIsRepairedAndMissingTextureIsRejected() {
        val repairedZip = ByteArrayOutputStream()
        ZipOutputStream(repairedZip).use { zos ->
            zos.putNextEntry(ZipEntry("Character.model3.json"))
            zos.write(
                """{"Version":3,"FileReferences":{"Moc":"Character.moc3","Textures":["textures/texture_00.png"]}}"""
                    .toByteArray()
            )
            zos.closeEntry()
            zos.putNextEntry(ZipEntry("Character.moc3"))
            zos.write(byteArrayOf(0x4D, 0x4F, 0x43, 0x33))
            zos.closeEntry()
            // Texture placed flat in root instead of textures/
            zos.putNextEntry(ZipEntry("texture_00.png"))
            zos.write(byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47))
            zos.closeEntry()
        }

        val missingZip = ByteArrayOutputStream()
        ZipOutputStream(missingZip).use { zos ->
            zos.putNextEntry(ZipEntry("Character.model3.json"))
            zos.write(
                """{"Version":3,"FileReferences":{"Moc":"Character.moc3","Textures":["textures/texture_00.png"]}}"""
                    .toByteArray()
            )
            zos.closeEntry()
            zos.putNextEntry(ZipEntry("Character.moc3"))
            zos.write(byteArrayOf(0x4D, 0x4F, 0x43, 0x33))
            zos.closeEntry()
        }

        val tmpRoot = Files.createTempDirectory("tex_validate_test").toFile()
        try {
            val repo = ProjectRepository(tmpRoot)
            val okProj = repo.createProjectFromZip("Repaired", ByteArrayInputStream(repairedZip.toByteArray()))
                .getOrThrow()
            assertTrue(
                java.io.File(okProj.baseModelDir, "textures/texture_00.png").isFile
            )

            val failRes = repo.createProjectFromZip("Missing", ByteArrayInputStream(missingZip.toByteArray()))
            assertTrue(failRes.isFailure)
        } finally {
            tmpRoot.deleteRecursively()
        }
    }

    @Test
    fun pngCropPixelRectAndAutoTrimComputeExpectedBounds() {
        val px = computePixelCropRect(
            NormalizedCropRect(left = 0.25f, top = 0.1f, right = 0.75f, bottom = 0.6f),
            imageWidth = 200,
            imageHeight = 100
        )
        assertEquals(50, px.left)
        assertEquals(10, px.top)
        assertEquals(100, px.width)
        assertEquals(50, px.height)

        // Degenerate reversed/out-of-bounds rect still clamps safely to >= 1x1 inside bounds
        val safe = computePixelCropRect(
            NormalizedCropRect(left = 1.2f, top = -0.5f, right = 0.0f, bottom = 2.0f),
            imageWidth = 64,
            imageHeight = 64
        )
        assertTrue(safe.left in 0..63)
        assertTrue(safe.top in 0..63)
        assertTrue(safe.width >= 1 && safe.left + safe.width <= 64)
        assertTrue(safe.height >= 1 && safe.top + safe.height <= 64)

        // Transparent 20x20 image with opaque 4x4 block at (8..11, 6..9)
        val w = 20
        val h = 20
        val pixels = IntArray(w * h) { 0x00000000 }
        assertNull(computeAutoTrimNormalizedFromArgb(pixels, w, h))

        for (y in 6..9) {
            for (x in 8..11) {
                pixels[y * w + x] = 0xFF112233.toInt()
            }
        }
        val trim = computeAutoTrimNormalizedFromArgb(pixels, w, h)
        assertNotNull(trim)
        val trimmedPx = computePixelCropRect(trim!!, w, h)
        // Includes 2px safety pad around [8..11] x [6..9] -> [6..14) x [4..12)
        assertEquals(6, trimmedPx.left)
        assertEquals(4, trimmedPx.top)
        assertEquals(8, trimmedPx.width)
        assertEquals(8, trimmedPx.height)
    }

    @Test
    fun autoZoomViewRectFramesCropWithPaddingAndClampsToImageBounds() {
        // Near-full crop stays at full image view
        val nearFull = computeAutoZoomViewRect(NormalizedCropRect(0.02f, 0.02f, 0.98f, 0.98f))
        assertTrue(nearFull.isFullImage())

        // Small centered crop zooms in while keeping breathing room on all 4 sides
        val centeredCrop = NormalizedCropRect(0.4f, 0.4f, 0.6f, 0.6f)
        val zoomed = computeAutoZoomViewRect(centeredCrop)
        assertTrue(zoomed.left < centeredCrop.left)
        assertTrue(zoomed.right > centeredCrop.right)
        assertTrue(zoomed.top < centeredCrop.top)
        assertTrue(zoomed.bottom > centeredCrop.bottom)
        assertTrue((zoomed.right - zoomed.left) < 0.6f)
        assertTrue((zoomed.bottom - zoomed.top) < 0.6f)

        // Corner crop stays safely inside [0, 1] and still encloses the entire crop box
        val cornerCrop = NormalizedCropRect(0f, 0f, 0.2f, 0.2f)
        val cornerView = computeAutoZoomViewRect(cornerCrop)
        assertEquals(0f, cornerView.left, 0.0001f)
        assertEquals(0f, cornerView.top, 0.0001f)
        assertTrue(cornerView.right > cornerCrop.right && cornerView.right <= 1f)
        assertTrue(cornerView.bottom > cornerCrop.bottom && cornerView.bottom <= 1f)
    }

    @Test
    fun motionClipEvaluatesLinearBezierSteppedAndLoopsFromModelDir() {
        val motionJson = """
            {
              "Version": 3,
              "Meta": {
                "Duration": 2.0,
                "Fps": 30.0,
                "Loop": true,
                "AreBeziersRestricted": true
              },
              "Curves": [
                {
                  "Target": "Parameter",
                  "Id": "PARAM_ANGLE_X",
                  "Segments": [0.0, 0.0, 0, 1.0, 20.0, 1, 1.33, 20.0, 1.66, 0.0, 2.0, 0.0]
                },
                {
                  "Target": "Parameter",
                  "Id": "PARAM_ARM_R_ORDER",
                  "Segments": [0.0, 0.0, 2, 1.0, 1.0, 0, 2.0, 1.0]
                },
                {
                  "Target": "PartOpacity",
                  "Id": "PartUpperBody",
                  "Segments": [0.0, 1.0, 0, 2.0, 1.0]
                }
              ]
            }
        """.trimIndent()

        val clip = com.ecosystemku.costumestudio.data.MotionClipLoader.parseMotionJson(
            "00_Wait_01.motion3.json",
            motionJson
        )
        assertNotNull(clip)
        assertTrue(clip!!.isIdle)
        assertEquals("Diam (Idle)", clip.label)
        assertEquals(2, clip.curves.size)

        val bounds = mapOf(
            "PARAM_ANGLE_X" to com.ecosystemku.costumestudio.model.ParamInfo(0, "PARAM_ANGLE_X", -30f, 30f, 0f),
            "PARAM_ARM_R_ORDER" to com.ecosystemku.costumestudio.model.ParamInfo(1, "PARAM_ARM_R_ORDER", 0f, 1f, 0f)
        )
        val atHalf = clip.evaluateInto(0.5f, mapOf("PARAM_ANGLE_X" to 0f), bounds)
        assertEquals(10f, atHalf["PARAM_ANGLE_X"]!!, 0.05f)
        assertEquals(0f, atHalf["PARAM_ARM_R_ORDER"]!!, 0.001f)

        val atOneFive = clip.evaluateInto(1.5f, emptyMap(), bounds)
        assertEquals(10f, atOneFive["PARAM_ANGLE_X"]!!, 0.2f)
        assertEquals(1f, atOneFive["PARAM_ARM_R_ORDER"]!!, 0.001f)

        val wrapped = clip.evaluateInto(2.5f, emptyMap(), bounds)
        assertEquals(atHalf["PARAM_ANGLE_X"]!!, wrapped["PARAM_ANGLE_X"]!!, 0.05f)

        val tmpDir = Files.createTempDirectory("motion_loader_test").toFile()
        try {
            val motionsDir = java.io.File(tmpDir, "motions").apply { mkdirs() }
            java.io.File(motionsDir, "00_Wait_01.motion3.json").writeText(motionJson)
            java.io.File(motionsDir, "00_Happy_01.motion3.json").writeText(motionJson)
            java.io.File(tmpDir, "Character.model3.json").writeText(
                """
                {
                  "Version": 3,
                  "FileReferences": {
                    "Moc": "Character.moc3",
                    "Motions": {
                      "": [
                        {"File": "motions/00_Happy_01.motion3.json"},
                        {"File": "motions/00_Wait_01.motion3.json"}
                      ]
                    }
                  }
                }
                """.trimIndent()
            )
            val list = com.ecosystemku.costumestudio.data.MotionClipLoader.loadFromModelDir(tmpDir)
            assertEquals(2, list.size)
            assertEquals("Diam (Idle)", list[0].label)
            assertEquals("Senang", list[1].label)
        } finally {
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun uiLabelsTranslateKonofanPartsParamsAndMisnamedArmDeformers() {
        assertEquals("Alis", com.ecosystemku.costumestudio.ui.friendlyPartName("PartEyebrow"))
        assertEquals("Kaki", com.ecosystemku.costumestudio.ui.friendlyPartName("PartFoot"))
        assertEquals("Angkat Bahu", com.ecosystemku.costumestudio.ui.friendlyParamName("PARAM_SHOLDER_POSITION"))
        assertEquals("Goyangan Baju Atas", com.ecosystemku.costumestudio.ui.friendlyParamName("PARAM_UPPER_BODY_FLUFFY"))
        assertEquals("Pose Tangan Kiri Layar 5", com.ecosystemku.costumestudio.ui.friendlyParamName("PARAM_HAND_R_05"))

        val leftShoulderDef = com.ecosystemku.costumestudio.model.DeformerInfo(
            index = 161,
            id = "B_ARM_R_71",
            kind = "rotation",
            parentDeformer = 160,
            boundParams = listOf("PARAM_SHOULDER_L_ROTATE")
        )
        assertEquals("Bahu Kanan Layar", com.ecosystemku.costumestudio.ui.friendlyDeformerName(leftShoulderDef))
        assertEquals("Pose Lucu Kanan", com.ecosystemku.costumestudio.ui.friendlyMotionName("00_Appeal_02_L.motion3.json"))
        assertEquals("Kaki Kiri Layar", com.ecosystemku.costumestudio.ui.friendlyPartName("PartFootR"))
        assertEquals("Kaki Kanan Layar", com.ecosystemku.costumestudio.ui.friendlyPartName("PartLegL"))
    }

    @Test
    fun legLayerPresetsTargetFootAndLowerBodyParts() {
        val presets = com.ecosystemku.costumestudio.ui.tabs.buildLayerPresets(
            listOf("PartBackHair", "PartHead", "PartFrontHair", "PartUpperBody", "PartLowerBody", "PartFoot")
        )
        val frontLeg = presets.firstOrNull { it.id == "front_leg" }
        val behindSkirt = presets.firstOrNull { it.id == "behind_skirt" }
        assertNotNull(frontLeg)
        assertNotNull(behindSkirt)
        assertEquals("Dpn Kaki", frontLeg!!.label)
        assertEquals(com.ecosystemku.costumestudio.model.DrawAnchorSide.AFTER, frontLeg.anchor.side)
        assertEquals("PartFoot", frontLeg.anchor.partId)
        assertEquals("Blkg Rok", behindSkirt!!.label)
        assertEquals(com.ecosystemku.costumestudio.model.DrawAnchorSide.BEFORE, behindSkirt.anchor.side)
        assertEquals("PartLowerBody", behindSkirt.anchor.partId)
    }

    @Test
    fun accessoryLayerPresetsAndBackLayerPairPlaceMidpointBehindArms() {
        val partUpper = com.ecosystemku.costumestudio.model.PartInfo(
            index = 0, id = "PartUpperBody", visible = true, meshCount = 2, minDrawOrder = 400f, maxDrawOrder = 435f
        )
        val partLower = com.ecosystemku.costumestudio.model.PartInfo(
            index = 1, id = "PartLowerBody", visible = true, meshCount = 2, minDrawOrder = 340f, maxDrawOrder = 420f
        )
        val partArmR = com.ecosystemku.costumestudio.model.PartInfo(
            index = 2, id = "PartArmR", visible = true, meshCount = 2, minDrawOrder = 460f, maxDrawOrder = 520f
        )
        val partArmL = com.ecosystemku.costumestudio.model.PartInfo(
            index = 3, id = "PartArmL", visible = true, meshCount = 2, minDrawOrder = 465f, maxDrawOrder = 530f
        )
        val parts = listOf(partUpper, partLower, partArmR, partArmL)
        val presets = com.ecosystemku.costumestudio.ui.tabs.buildLayerPresets(
            partIds = parts.map { it.id },
            parts = parts
        )

        val behindBody = presets.firstOrNull { it.id == "behind_body" }
        assertNotNull(behindBody)
        assertEquals("Blkg Badan", behindBody!!.label)
        assertEquals(DrawAnchorSide.BEFORE, behindBody.anchor.side)
        assertEquals("PartLowerBody", behindBody.anchor.partId)
        assertEquals(338f, behindBody.anchor.value, 0.001f)
        assertNull(presets.firstOrNull { it.id == "front_body_behind_arms" })

        // When an arm part mixes a low back-sleeve mesh (200) and a front arm mesh (500),
        // mesh-level inspection still picks the front arm mesh above the torso.
        val mixedArmParts = listOf(
            partUpper,
            partLower,
            partArmR.copy(minDrawOrder = 200f, maxDrawOrder = 520f),
            partArmL.copy(minDrawOrder = 210f, maxDrawOrder = 530f)
        )
        val mixedMeshes = listOf(
            com.ecosystemku.costumestudio.model.ArtMeshInfo(0, "ArtMesh_BackSleeveR", 2, 200f, true),
            com.ecosystemku.costumestudio.model.ArtMeshInfo(1, "ArtMesh_FrontArmR", 2, 500f, true),
            com.ecosystemku.costumestudio.model.ArtMeshInfo(2, "ArtMesh_FrontArmL", 3, 510f, true)
        )
        val mixedAnchor = com.ecosystemku.costumestudio.ui.resolveFrontBodyBehindArmsAnchor(
            partIds = mixedArmParts.map { it.id },
            parts = mixedArmParts,
            meshes = mixedMeshes
        )
        assertEquals(DrawAnchorSide.EXACT, mixedAnchor.side)
        assertEquals(468f, mixedAnchor.value, 0.001f)

        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(1000f, 2000f, 500f, 1000f, 1f),
            parts = parts,
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList()
        )
        val bag = CostumeItem(
            id = "bag_1",
            name = "Tas Selempang",
            sourcePngPath = "/tmp/bag.png",
            transform = ItemTransform(centerX = -20f, centerY = -300f, scaleX = 0.9f, scaleY = 0.9f, rotationDeg = 5f),
            attachTarget = AttachTarget.BODY
        )
        val (front, back) = com.ecosystemku.costumestudio.ui.createAccessoryBackLayerPair(bag, summary, "bag_back")
        assertEquals("Tas Selempang (Depan)", front.name)
        assertEquals(DrawAnchorSide.EXACT, front.drawOrderAnchor.side)
        assertEquals(448f, front.drawOrderAnchor.value, 0.001f)
        assertEquals("bag_back", back.id)
        assertEquals("Tas Selempang (Belakang)", back.name)
        assertEquals(DrawAnchorSide.BEFORE, back.drawOrderAnchor.side)
        assertEquals("PartLowerBody", back.drawOrderAnchor.partId)
        assertEquals(338f, back.drawOrderAnchor.value, 0.001f)
        assertEquals(bag.transform, back.transform)
        assertEquals(bag.sourcePngPath, back.sourcePngPath)

        // Rem-style rig: PartArmR/PartArmL rest below PartUpperBody (350 < 400) while PartBackHair is 200.
        // Blkg Badan and back-layer pairs must anchor BEFORE PartArmR (348), behind upper sleeves yet in front of back hair.
        val remParts = listOf(
            com.ecosystemku.costumestudio.model.PartInfo(index = 0, id = "PartBackHair", visible = true, meshCount = 2, minDrawOrder = 200f, maxDrawOrder = 200f),
            com.ecosystemku.costumestudio.model.PartInfo(index = 1, id = "PartArmR", visible = true, meshCount = 4, minDrawOrder = 350f, maxDrawOrder = 380f),
            com.ecosystemku.costumestudio.model.PartInfo(index = 2, id = "PartArmL", visible = true, meshCount = 4, minDrawOrder = 350f, maxDrawOrder = 380f),
            com.ecosystemku.costumestudio.model.PartInfo(index = 3, id = "PartUpperBody", visible = true, meshCount = 4, minDrawOrder = 400f, maxDrawOrder = 445f),
            com.ecosystemku.costumestudio.model.PartInfo(index = 4, id = "PartLowerBody", visible = true, meshCount = 2, minDrawOrder = 420f, maxDrawOrder = 430f)
        )
        val remBehind = com.ecosystemku.costumestudio.ui.resolveBehindBodyAnchor(remParts.map { it.id }, remParts)
        assertEquals(DrawAnchorSide.BEFORE, remBehind.side)
        assertEquals("PartArmR", remBehind.partId)
        assertEquals(348f, remBehind.value, 0.001f)
        val remSummary = summary.copy(parts = remParts)
        val (_, remBackCape) = com.ecosystemku.costumestudio.ui.createAccessoryBackLayerPair(bag, remSummary, "cape_back")
        assertEquals(remBehind, remBackCape.drawOrderAnchor)
        assertEquals(
            remBehind,
            com.ecosystemku.costumestudio.ui.defaultAnchorForCostumeZone(
                com.ecosystemku.costumestudio.ui.CostumeZone.BACK_BODY,
                remSummary
            )
        )
    }

    @Test
    fun hideOnMotionFieldsSerializeMirrorAndDetectPresets() {
        val json = kotlinx.serialization.json.Json { ignoreUnknownKeys = true; encodeDefaults = true }
        val item = CostumeItem(
            id = "bag_h1",
            name = "Tas",
            sourcePngPath = "/tmp/bag.png",
            hideOnMotionParamIds = listOf("PARAM_SHOULDER_R_ROTATE", "PARAM_ARM_R_ROTATE"),
            hideOnMotionThreshold = 0.10f
        )
        val encoded = json.encodeToString(CostumeItem.serializer(), item)
        val decoded = json.decodeFromString(CostumeItem.serializer(), encoded)
        assertEquals(listOf("PARAM_SHOULDER_R_ROTATE", "PARAM_ARM_R_ROTATE"), decoded.hideOnMotionParamIds)
        assertEquals(0.10f, decoded.hideOnMotionThreshold, 0.001f)

        // Legacy JSON without hideOnMotion fields still decodes cleanly
        val legacy = """{"id":"old","name":"Old","sourcePngPath":"/tmp/a.png"}"""
        val decodedLegacy = json.decodeFromString(CostumeItem.serializer(), legacy)
        assertTrue(decodedLegacy.hideOnMotionParamIds.isEmpty())
        assertEquals(0.18f, decodedLegacy.hideOnMotionThreshold, 0.001f)

        val params = listOf(
            com.ecosystemku.costumestudio.model.ParamInfo(0, "PARAM_SHOULDER_R_ROTATE", -30f, 30f, 0f),
            com.ecosystemku.costumestudio.model.ParamInfo(1, "PARAM_SHOULDER_L_ROTATE", -30f, 30f, 0f),
            com.ecosystemku.costumestudio.model.ParamInfo(2, "PARAM_ARM_R_ROTATE", -20f, 150f, 0f),
            com.ecosystemku.costumestudio.model.ParamInfo(3, "PARAM_ARM_L_ROTATE", -20f, 150f, 0f)
        )
        assertEquals(
            listOf("PARAM_SHOULDER_R_ROTATE", "PARAM_SHOULDER_L_ROTATE", "PARAM_ARM_R_ROTATE", "PARAM_ARM_L_ROTATE"),
            com.ecosystemku.costumestudio.ui.tabs.detectHideOnMotionPresetParams(params, "both_arms")
        )
        assertEquals(
            listOf("PARAM_SHOULDER_R_ROTATE", "PARAM_ARM_R_ROTATE"),
            com.ecosystemku.costumestudio.ui.tabs.detectHideOnMotionPresetParams(params, "arm_r")
        )
        assertEquals(
            listOf("PARAM_SHOULDER_L_ROTATE", "PARAM_ARM_L_ROTATE"),
            com.ecosystemku.costumestudio.ui.tabs.detectHideOnMotionPresetParams(params, "arm_l")
        )

        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(1000f, 2000f, 500f, 1000f, 1f),
            parts = emptyList(),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = params
        )
        val mirrored = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(item, summary, "bag_h2")
        assertEquals(listOf("PARAM_SHOULDER_L_ROTATE", "PARAM_ARM_L_ROTATE"), mirrored.hideOnMotionParamIds)
    }

    @Test
    fun mirrorCostumeItemSwapsPositionRotationArmTargetDeformerAndVisibility() {
        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(2000f, 2000f, 1000f, 1000f, 1f),
            parts = listOf(
                com.ecosystemku.costumestudio.model.PartInfo(0, "PartArmR", null, true, 2, 500f, 520f),
                com.ecosystemku.costumestudio.model.PartInfo(1, "PartArmL", null, true, 2, 500f, 520f)
            ),
            meshes = listOf(
                com.ecosystemku.costumestudio.model.ArtMeshInfo(0, "ArtMesh_HandR_05", 0, 520f, true, listOf("PARAM_HAND_R_05")),
                com.ecosystemku.costumestudio.model.ArtMeshInfo(1, "ArtMesh_HandL_05", 1, 520f, true, listOf("PARAM_HAND_L_05"))
            ),
            deformers = listOf(
                com.ecosystemku.costumestudio.model.DeformerInfo(0, "B_ARM_R_70", "rotation", null, listOf("PARAM_SHOULDER_R_ROTATE")),
                // Copy-pasted opposite-side ID like Konofan models
                com.ecosystemku.costumestudio.model.DeformerInfo(1, "B_ARM_R_71", "rotation", null, listOf("PARAM_SHOULDER_L_ROTATE"))
            ),
            parameters = emptyList()
        )

        val cuffLeft = CostumeItem(
            id = "c1",
            name = "Manset (Kiri)",
            sourcePngPath = "/tmp/cuff.png",
            transform = ItemTransform(centerX = -140f, centerY = -220f, scaleX = 1.2f, scaleY = 1.2f, rotationDeg = 18f),
            attachTarget = AttachTarget.ARM_R,
            drawOrderAnchor = DrawOrderAnchor(com.ecosystemku.costumestudio.model.DrawAnchorSide.AFTER, "PartArmR", 520f),
            mirrorX = false,
            followVisibilityId = "ArtMesh_HandR_05",
            invertFollowVisibility = true
        )
        val mirrored = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(cuffLeft, summary, "c2")
        assertEquals("c2", mirrored.id)
        assertEquals("Manset (Kanan)", mirrored.name)
        assertEquals(140f, mirrored.transform.centerX, 0.001f)
        assertEquals(-220f, mirrored.transform.centerY, 0.001f)
        assertEquals(-18f, mirrored.transform.rotationDeg, 0.001f)
        assertEquals(AttachTarget.ARM_L, mirrored.attachTarget)
        assertEquals("PartArmL", mirrored.drawOrderAnchor.partId)
        assertEquals("ArtMesh_HandL_05", mirrored.followVisibilityId)
        assertTrue(mirrored.mirrorX)
        assertTrue(mirrored.invertFollowVisibility)

        val customArm = cuffLeft.copy(
            id = "c3",
            name = "Lengan",
            attachTarget = AttachTarget.CUSTOM,
            targetDeformerId = "B_ARM_R_70",
            drawOrderAnchor = DrawOrderAnchor(DrawAnchorSide.AFTER, "ArtMesh_HandR_05", 500f)
        )
        val mirroredCustom = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(customArm, summary, "c4")
        assertEquals("Lengan (Cermin)", mirroredCustom.name)
        assertEquals("B_ARM_R_71", mirroredCustom.targetDeformerId)
        assertEquals("ArtMesh_HandL_05", mirroredCustom.drawOrderAnchor.partId)

        val exactAnchorItem = cuffLeft.copy(
            id = "c5",
            drawOrderAnchor = DrawOrderAnchor(DrawAnchorSide.EXACT, null, 487f)
        )
        val mirroredExact = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(exactAnchorItem, summary, "c6")
        assertEquals(DrawAnchorSide.EXACT, mirroredExact.drawOrderAnchor.side)
        assertEquals(487f, mirroredExact.drawOrderAnchor.value, 0.001f)
    }

    @Test
    fun followVisibilityFieldsSerializeAndDefaultCleanly() {
        val json = kotlinx.serialization.json.Json { ignoreUnknownKeys = true; encodeDefaults = true }
        val item = CostumeItem(
            id = "vis1",
            name = "Lengan Dalam",
            sourcePngPath = "/tmp/in.png",
            followVisibilityId = "ArtMesh_HandR_05",
            invertFollowVisibility = true
        )
        val encoded = json.encodeToString(CostumeItem.serializer(), item)
        val decoded = json.decodeFromString(CostumeItem.serializer(), encoded)
        assertEquals("ArtMesh_HandR_05", decoded.followVisibilityId)
        assertTrue(decoded.invertFollowVisibility)

        // Legacy JSON without followVisibility fields still decodes cleanly
        val legacy = """{"id":"old","name":"Old","sourcePngPath":"/tmp/a.png"}"""
        val decodedLegacy = json.decodeFromString(CostumeItem.serializer(), legacy)
        assertEquals(null, decodedLegacy.followVisibilityId)
        assertFalse(decodedLegacy.invertFollowVisibility)
    }

    @Test
    fun duplicateInPlaceAndAutoFitTransformComputeExactBounds() {
        val src = CostumeItem(
            id = "front1",
            name = "Baju Depan",
            sourcePngPath = "/tmp/front.png",
            transform = ItemTransform(
                centerX = -32f,
                centerY = -410f,
                scaleX = 0.85f,
                scaleY = 0.85f,
                rotationDeg = 12f
            ),
            attachTarget = AttachTarget.BODY,
            drawOrderAnchor = DrawOrderAnchor(DrawAnchorSide.AFTER, "PartUpperBody", 520f),
            mirrorX = true
        )
        val dup = com.ecosystemku.costumestudio.ui.duplicateCostumeItemInPlace(src, "back1")
        assertEquals("back1", dup.id)
        assertEquals("Baju Depan (Salinan)", dup.name)
        assertEquals(src.transform, dup.transform)
        assertEquals(src.mirrorX, dup.mirrorX)
        assertEquals(src.attachTarget, dup.attachTarget)
        assertEquals(src.drawOrderAnchor, dup.drawOrderAnchor)

        // Avoiding stacked "(Salinan) (Salinan)"
        val dup2 = com.ecosystemku.costumestudio.ui.duplicateCostumeItemInPlace(dup, "back2")
        assertEquals("Baju Depan (Salinan)", dup2.name)

        // Auto-fit computes exact uniform scale from PartInfo width/height and pixelsPerUnit
        val upperPart = com.ecosystemku.costumestudio.model.PartInfo(
            index = 0,
            id = "PartUpperBody",
            visible = true,
            meshCount = 2,
            minDrawOrder = 400f,
            maxDrawOrder = 450f,
            centerX = 10f,
            centerY = -520f,
            width = 300f,
            height = 400f
        )
        val armPart = com.ecosystemku.costumestudio.model.PartInfo(
            index = 1,
            id = "PartArmR",
            visible = true,
            meshCount = 2,
            minDrawOrder = 480f,
            maxDrawOrder = 510f,
            centerX = -160f,
            centerY = -480f,
            width = 120f,
            height = 360f
        )
        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(1000f, 2000f, 500f, 1000f, 2f),
            parts = listOf(upperPart, armPart),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList(),
            resolvedAnchors = emptyMap()
        )
        val resolved = com.ecosystemku.costumestudio.ui.resolveTargetPartForItem(
            src.copy(attachTarget = AttachTarget.ARM_R),
            summary
        )
        assertEquals("PartArmR", resolved?.id)

        // Image 600x400 px with ppu=2 => baseModelW=300, baseModelH=200.
        // Fitting into upperPart (300x400): scaleW=1.0, scaleH=2.0 => uniform min=1.0
        val fitted = com.ecosystemku.costumestudio.ui.computeAutoFitTransform(
            part = upperPart,
            imageWidthPx = 600,
            imageHeightPx = 400,
            pixelsPerUnit = 2f
        )
        assertEquals(10f, fitted.centerX, 0.001f)
        assertEquals(-520f, fitted.centerY, 0.001f)
        assertEquals(1.0f, fitted.scaleX, 0.001f)
        assertEquals(1.0f, fitted.scaleY, 0.001f)
    }

    @Test
    fun fullCostumeSplitterMapsExactCoordinatesRespectsBrushAndOverlapWithoutBleedingIntoSkip() {
        val meta = com.ecosystemku.costumestudio.model.TemplateRenderMeta(
            imageWidth = 1024,
            imageHeight = 1536,
            zoneWidth = 40,
            zoneHeight = 60,
            frameMinX = -500f,
            frameMinY = -1000f,
            frameMaxX = 500f,
            frameMaxY = 500f,
            pixelsPerUnit = 1f,
            guidePngPath = "/tmp/g.png",
            zoneMapPath = "/tmp/z.bin"
        )

        // Matching 2:3 aspect at default alignment covers exactly [0..1, 0..1]
        val exactOverlay = com.ecosystemku.costumestudio.ui.computeOverlayNormRect(
            imageWidth = 512,
            imageHeight = 768,
            templateWidth = 1024,
            templateHeight = 1536,
            alignment = com.ecosystemku.costumestudio.ui.FullCostumeAlignment()
        )
        assertEquals(0f, exactOverlay.left, 0.0001f)
        assertEquals(0f, exactOverlay.top, 0.0001f)
        assertEquals(1f, exactOverlay.right, 0.0001f)
        assertEquals(1f, exactOverlay.bottom, 0.0001f)

        // Build a 40x60 zone grid: left half = ARM_R, right half = UPPER_BODY, top strip = SKIP
        val zw = 40
        val zh = 60
        val grid = ByteArray(zw * zh)
        for (y in 0 until zh) {
            for (x in 0 until zw) {
                grid[y * zw + x] = when {
                    y < 10 -> com.ecosystemku.costumestudio.ui.CostumeZone.SKIP.id
                    x < 20 -> com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R.id
                    else -> com.ecosystemku.costumestudio.ui.CostumeZone.UPPER_BODY.id
                }
            }
        }

        // Brush stroke paints HEAD at center-top
        val painted = com.ecosystemku.costumestudio.ui.paintZoneBrushStroke(
            zoneGrid = grid,
            zoneWidth = zw,
            zoneHeight = zh,
            fromNormX = 0.5f,
            fromNormY = 0.05f,
            toNormX = 0.55f,
            toNormY = 0.05f,
            radiusNormX = 0.08f,
            targetZoneId = com.ecosystemku.costumestudio.ui.CostumeZone.HEAD.id
        )
        assertTrue(painted)
        assertEquals(com.ecosystemku.costumestudio.ui.CostumeZone.HEAD.id, grid[3 * zw + 20])

        // Overlap for ARM_R extends into UPPER_BODY (x=21, y=30) but NEVER into SKIP (x=5, y=9)
        val armWeights = com.ecosystemku.costumestudio.ui.buildZoneWeightMap(
            zoneGrid = grid,
            zoneWidth = zw,
            zoneHeight = zh,
            targetZoneId = com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R.id,
            overlapCells = 4
        )
        assertTrue(armWeights[30 * zw + 21] > 0.5f)
        assertEquals(0f, armWeights[9 * zw + 5], 0.0001f)
        // Top shoulder-cap overlap into UPPER_BODY rounds off instead of creating a boxy corner
        assertTrue(armWeights[10 * zw + 20] < armWeights[30 * zw + 21] * 0.2f)
        assertTrue(armWeights[12 * zw + 20] < armWeights[30 * zw + 20])

        // Synthetic 80x120 full costume image with opaque pixels across y in 30..90, x in 10..70
        val srcW = 80
        val srcH = 120
        val srcPixels = IntArray(srcW * srcH)
        for (y in 30 until 90) {
            for (x in 10 until 70) {
                srcPixels[y * srcW + x] = 0xFF3399FF.toInt()
            }
        }

        val armSlice = com.ecosystemku.costumestudio.ui.extractZoneSlice(
            srcPixels = srcPixels,
            srcWidth = srcW,
            srcHeight = srcH,
            zoneGrid = grid,
            zoneWidth = zw,
            zoneHeight = zh,
            overlay = exactOverlay,
            zone = com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R,
            overlapCells = 0
        )
        val bodySlice = com.ecosystemku.costumestudio.ui.extractZoneSlice(
            srcPixels = srcPixels,
            srcWidth = srcW,
            srcHeight = srcH,
            zoneGrid = grid,
            zoneWidth = zw,
            zoneHeight = zh,
            overlay = exactOverlay,
            zone = com.ecosystemku.costumestudio.ui.CostumeZone.UPPER_BODY,
            overlapCells = 0
        )
        assertNotNull(armSlice)
        assertNotNull(bodySlice)
        assertTrue(armSlice!!.leftPx < bodySlice!!.leftPx)

        // Exact world-space transform maps a full-frame slice [0..80, 0..120] back to exact frame center & scale
        val fullTx = com.ecosystemku.costumestudio.ui.computeExactZoneItemTransform(
            meta = meta,
            overlay = exactOverlay,
            srcWidth = 80,
            srcHeight = 120,
            sliceLeftPx = 0,
            sliceTopPx = 0,
            sliceWidthPx = 80,
            sliceHeightPx = 120,
            normalizedWidthPx = 80,
            normalizedHeightPx = 120
        )
        assertEquals(0f, fullTx.centerX, 0.001f)
        assertEquals(-250f, fullTx.centerY, 0.001f)
        assertEquals(1000f / 80f, fullTx.scaleX, 0.01f)
        assertEquals(1500f / 120f, fullTx.scaleY, 0.01f)
    }

    @Test
    fun aiProviderUrlNormalizationJsonParsingAndEdgeAwareSnappingWorkCorrectly() {
        // 1. Custom Gemini & OpenAI-Compatible URL resolution
        assertEquals(
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent",
            com.ecosystemku.costumestudio.ai.buildGeminiEndpointUrl(
                "https://generativelanguage.googleapis.com",
                "gemini-2.5-flash"
            )
        )
        assertEquals(
            "https://relay.example.com/v1beta/models/gemini-2.5-pro:generateContent",
            com.ecosystemku.costumestudio.ai.buildGeminiEndpointUrl(
                "https://relay.example.com/v1beta/",
                "models/gemini-2.5-pro"
            )
        )
        assertEquals(
            "https://proxy.example.com/v1/chat/completions",
            com.ecosystemku.costumestudio.ai.buildOpenAiChatUrl("https://proxy.example.com")
        )
        assertEquals(
            "https://openrouter.ai/api/v1/chat/completions",
            com.ecosystemku.costumestudio.ai.buildOpenAiChatUrl("https://openrouter.ai/api/v1/")
        )
        assertTrue(com.ecosystemku.costumestudio.ai.validateAndNormalizeBaseUrl("https://api.relay.dev/v1").isSuccess)
        assertTrue(com.ecosystemku.costumestudio.ai.validateAndNormalizeBaseUrl("http://192.168.1.10:8080/v1").isSuccess)
        assertTrue(com.ecosystemku.costumestudio.ai.validateAndNormalizeBaseUrl("http://public-insecure.example.com").isFailure)

        // 2. Resilient JSON parsing with <think> block, markdown fences, and auto screen-side disambiguation
        val rawAiOutput = """
            <think>Analyzing gothic dress layout...</think>
            ```json
            {
              "zones": [
                { "zone": "HEAD", "polygons": [[[350, 50], [650, 50], [650, 180], [350, 180]]] },
                { "zone": "ARM_L", "polygons": [[[100, 300], [340, 300], [340, 620], [100, 620]]] },
                { "zone": "ARM_R", "polygons": [[[660, 300], [900, 300], [900, 620], [660, 620]]] },
                { "zone": "SKIRT", "polygons": [[[260, 550], [740, 550], [820, 820], [180, 820]]] }
              ]
            }
            ```
        """.trimIndent()
        val parsed = com.ecosystemku.costumestudio.ai.parseAiZoneDetectionJson(rawAiOutput).getOrThrow()
        assertEquals(4, parsed.detectedZonesCount)
        val leftSidePoly = parsed.polygons.first { it.points.first().first < 0.2f }
        val rightSidePoly = parsed.polygons.first { it.points.first().first > 0.6f }
        assertEquals(com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R, leftSidePoly.zone)
        assertEquals(com.ecosystemku.costumestudio.ui.CostumeZone.ARM_L, rightSidePoly.zone)

        // 3. Hybrid Edge-Aware Refinement:
        //    - Detached headband island stays 100% HEAD even if AI polygon only covered part of it
        //    - Connected sleeve + skirt island with dark outline seam at x=20:
        //      rough AI boundary off by 2 cells (at x=22) snaps right onto x=20!
        val zw = 40
        val zh = 60
        val pixels = IntArray(zw * zh)
        for (y in 4..10) {
            for (x in 10..30) {
                pixels[y * zw + x] = 0xFFD8C4E0.toInt()
            }
        }
        for (y in 20..50) {
            for (x in 6..34) {
                pixels[y * zw + x] = when {
                    x < 20 -> 0xFF70788A.toInt()
                    x == 20 -> 0xFF121014.toInt()
                    else -> 0xFFE87CA8.toInt()
                }
            }
        }

        val fallback = ByteArray(zw * zh) { com.ecosystemku.costumestudio.ui.CostumeZone.UPPER_BODY.id }
        val overlay = com.ecosystemku.costumestudio.ui.OverlayNormRect(0f, 0f, 1f, 1f)
        val roughPolys = listOf(
            com.ecosystemku.costumestudio.ui.AiZonePolygon(
                zone = com.ecosystemku.costumestudio.ui.CostumeZone.HEAD,
                points = listOf(0.30f to 0.06f, 0.65f to 0.06f, 0.65f to 0.18f, 0.30f to 0.18f)
            ),
            com.ecosystemku.costumestudio.ui.AiZonePolygon(
                zone = com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R,
                points = listOf(0.15f to 0.33f, 0.55f to 0.33f, 0.55f to 0.85f, 0.15f to 0.85f)
            ),
            com.ecosystemku.costumestudio.ui.AiZonePolygon(
                zone = com.ecosystemku.costumestudio.ui.CostumeZone.SKIRT,
                points = listOf(0.55f to 0.33f, 0.88f to 0.33f, 0.88f to 0.85f, 0.55f to 0.85f)
            )
        )

        val refined = com.ecosystemku.costumestudio.ui.refineAiPolygonsWithCostumeEdges(
            polygons = roughPolys,
            costumePreviewPixels = pixels,
            previewWidth = zw,
            previewHeight = zh,
            overlay = overlay,
            zoneWidth = zw,
            zoneHeight = zh,
            fallbackZoneGrid = fallback,
            boundaryBandCells = 4
        )

        assertEquals(com.ecosystemku.costumestudio.ui.CostumeZone.HEAD.id, refined[6 * zw + 10])
        assertEquals(com.ecosystemku.costumestudio.ui.CostumeZone.SKIRT.id, refined[35 * zw + 21])
        assertEquals(com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R.id, refined[35 * zw + 19])

        // 4. Third-party OpenAI-Compatible response quirks: SSE streaming, reasoning_content fallback, finish_reason errors
        val ssePayload = """
            data: {"choices":[{"delta":{"content":"{\"zones\":["}}]}
            data: {"choices":[{"delta":{"content":"{\"zone\":\"HEAD\",\"polygons\":[[[100,50],[200,50],[200,150]]]}]}"}}]}
            data: [DONE]
        """.trimIndent()
        val fromSse = com.ecosystemku.costumestudio.ai.extractOpenAiResponseText(ssePayload)
        assertTrue(com.ecosystemku.costumestudio.ai.parseAiZoneDetectionJson(fromSse).isSuccess)

        val reasoningOnlyJson = """
            {"choices":[{"finish_reason":"length","message":{"content":null,"reasoning_content":"Here is the json: {\"zones\":[{\"zone\":\"SKIRT\",\"polygons\":[[[200,500],[800,500],[800,800]]]}]}"}}]}
        """.trimIndent()
        val fromReasoning = com.ecosystemku.costumestudio.ai.extractOpenAiResponseText(reasoningOnlyJson)
        assertTrue(com.ecosystemku.costumestudio.ai.parseAiZoneDetectionJson(fromReasoning).isSuccess)

        val emptyFilterErr = runCatching {
            com.ecosystemku.costumestudio.ai.extractOpenAiResponseText(
                """{"choices":[{"finish_reason":"content_filter","message":{"content":""}}]}"""
            )
        }.exceptionOrNull()
        assertNotNull(emptyFilterErr)
        assertTrue(emptyFilterErr!!.message!!.contains("content_filter"))
    }

    @Test
    fun aPoseArmUnrotationMapsSplitArmSlicesBackToRestPoseAndLeavesTorsoUntouched() {
        // Screen-left arm (ARM_R): shoulder pivot (-110, -450), swung +30 deg outward in A-pose.
        // Inverse rotation back to rest pose is -30 deg around the same pivot.
        val rad30 = Math.toRadians(30.0)
        val restArmRCx = -110f
        val restArmRCy = -290f
        // Forward +30 deg rotation around (-110, -450): dx=0, dy=+160 -> (-110 - 160*sin30, -450 + 160*cos30)
        val aposeArmRCx = -110f - (160.0 * kotlin.math.sin(rad30)).toFloat()
        val aposeArmRCy = -450f + (160.0 * kotlin.math.cos(rad30)).toFloat()

        // Screen-right arm (ARM_L): shoulder pivot (+110, -450), swung -30 deg outward in A-pose.
        // Inverse rotation back to rest pose is +30 deg.
        val restArmLCx = 110f
        val restArmLCy = -290f
        val aposeArmLCx = 110f + (160.0 * kotlin.math.sin(rad30)).toFloat()
        val aposeArmLCy = -450f + (160.0 * kotlin.math.cos(rad30)).toFloat()

        val meta = com.ecosystemku.costumestudio.model.TemplateRenderMeta(
            imageWidth = 1000,
            imageHeight = 1500,
            zoneWidth = 250,
            zoneHeight = 375,
            frameMinX = -500f,
            frameMinY = -1000f,
            frameMaxX = 500f,
            frameMaxY = 500f,
            pixelsPerUnit = 1f,
            guidePngPath = "/tmp/g_apose.png",
            zoneMapPath = "/tmp/z_apose.bin",
            useAPose = true,
            aPoseSupported = true,
            armRUnrotate = com.ecosystemku.costumestudio.model.ArmUnrotateTransform(
                aposeCenterX = aposeArmRCx,
                aposeCenterY = aposeArmRCy,
                restCenterX = restArmRCx,
                restCenterY = restArmRCy,
                rotDeg = -30f
            ),
            armLUnrotate = com.ecosystemku.costumestudio.model.ArmUnrotateTransform(
                aposeCenterX = aposeArmLCx,
                aposeCenterY = aposeArmLCy,
                restCenterX = restArmLCx,
                restCenterY = restArmLCy,
                rotDeg = 30f
            )
        )

        val overlay = com.ecosystemku.costumestudio.ui.OverlayNormRect(0f, 0f, 1f, 1f)
        // Place ARM_R slice centered directly on the A-pose arm centroid:
        // modelX = -500 + cx_px -> cx_px = aposeArmRCx + 500; modelY = -1000 + cy_px -> cy_px = aposeArmRCy + 1000
        val armRLeft = (aposeArmRCx + 500f - 50f).toInt()
        val armRTop = (aposeArmRCy + 1000f - 100f).toInt()
        val txArmR = com.ecosystemku.costumestudio.ui.computeExactZoneItemTransform(
            meta = meta,
            overlay = overlay,
            srcWidth = 1000,
            srcHeight = 1500,
            sliceLeftPx = armRLeft,
            sliceTopPx = armRTop,
            sliceWidthPx = 100,
            sliceHeightPx = 200,
            normalizedWidthPx = 100,
            normalizedHeightPx = 200,
            zone = com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R
        )
        assertEquals(restArmRCx, txArmR.centerX, 1.5f)
        assertEquals(restArmRCy, txArmR.centerY, 1.5f)
        assertEquals(-30f, txArmR.rotationDeg, 0.01f)

        val armLLeft = (aposeArmLCx + 500f - 50f).toInt()
        val armLTop = (aposeArmLCy + 1000f - 100f).toInt()
        val txArmL = com.ecosystemku.costumestudio.ui.computeExactZoneItemTransform(
            meta = meta,
            overlay = overlay,
            srcWidth = 1000,
            srcHeight = 1500,
            sliceLeftPx = armLLeft,
            sliceTopPx = armLTop,
            sliceWidthPx = 100,
            sliceHeightPx = 200,
            normalizedWidthPx = 100,
            normalizedHeightPx = 200,
            zone = com.ecosystemku.costumestudio.ui.CostumeZone.ARM_L
        )
        assertEquals(restArmLCx, txArmL.centerX, 1.5f)
        assertEquals(restArmLCy, txArmL.centerY, 1.5f)
        assertEquals(30f, txArmL.rotationDeg, 0.01f)

        // Torso & skirt slices must NOT be rotated in A-pose
        val txSkirt = com.ecosystemku.costumestudio.ui.computeExactZoneItemTransform(
            meta = meta,
            overlay = overlay,
            srcWidth = 1000,
            srcHeight = 1500,
            sliceLeftPx = 350,
            sliceTopPx = 700,
            sliceWidthPx = 300,
            sliceHeightPx = 300,
            normalizedWidthPx = 300,
            normalizedHeightPx = 300,
            zone = com.ecosystemku.costumestudio.ui.CostumeZone.SKIRT
        )
        assertEquals(0f, txSkirt.centerX, 0.01f)
        assertEquals(-150f, txSkirt.centerY, 0.01f)
        assertEquals(0f, txSkirt.rotationDeg, 0.001f)
    }

    @Test
    fun legSideTargetsSerializeMirrorSwapAndResolvePartsCleanly() {
        val json = kotlinx.serialization.json.Json { ignoreUnknownKeys = true; encodeDefaults = true }
        val sockR = CostumeItem(
            id = "sock_r",
            name = "Kaos Kaki Kiri",
            sourcePngPath = "/tmp/sock_r.png",
            transform = ItemTransform(centerX = -80f, centerY = -400f, scaleX = 1f, scaleY = 1f, rotationDeg = 8f),
            attachTarget = AttachTarget.LEG_R,
            drawOrderAnchor = DrawOrderAnchor(DrawAnchorSide.AFTER, "PartFootR", 300f)
        )
        val encoded = json.encodeToString(CostumeItem.serializer(), sockR)
        assertTrue(encoded.contains("\"LEG_R\""))
        val decoded = json.decodeFromString(CostumeItem.serializer(), encoded)
        assertEquals(AttachTarget.LEG_R, decoded.attachTarget)

        // Legacy LEG target still deserializes seamlessly for backward compatibility
        val legacyDecoded = json.decodeFromString(
            CostumeItem.serializer(),
            encoded.replace("\"LEG_R\"", "\"LEG\"")
        )
        assertEquals(AttachTarget.LEG, legacyDecoded.attachTarget)

        val partFootR = com.ecosystemku.costumestudio.model.PartInfo(
            index = 0, id = "PartFootR", visible = true, meshCount = 1, minDrawOrder = 290f, maxDrawOrder = 310f, centerX = -80f, centerY = -400f
        )
        val partFootL = com.ecosystemku.costumestudio.model.PartInfo(
            index = 1, id = "PartFootL", visible = true, meshCount = 1, minDrawOrder = 290f, maxDrawOrder = 310f, centerX = 80f, centerY = -400f
        )
        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(1000f, 2000f, 500f, 1000f, 1f),
            parts = listOf(partFootR, partFootL),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList(),
            resolvedAnchors = emptyMap()
        )

        val mirrored = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(sockR, summary, "sock_l")
        assertEquals(AttachTarget.LEG_L, mirrored.attachTarget)
        assertEquals("PartFootL", mirrored.drawOrderAnchor.partId)
        assertEquals(80f, mirrored.transform.centerX, 0.001f)
        assertEquals(-8f, mirrored.transform.rotationDeg, 0.001f)

        // Full costume splitter maps LEG_R -> AttachTarget.LEG_R & LEG_L -> AttachTarget.LEG_L
        assertEquals(AttachTarget.LEG_R, com.ecosystemku.costumestudio.ui.CostumeZone.LEG_R.attachTarget)
        assertEquals(AttachTarget.LEG_L, com.ecosystemku.costumestudio.ui.CostumeZone.LEG_L.attachTarget)
        assertEquals(
            "PartFootR",
            com.ecosystemku.costumestudio.ui.defaultAnchorForCostumeZone(
                com.ecosystemku.costumestudio.ui.CostumeZone.LEG_R,
                summary
            ).partId
        )
        assertEquals(
            "PartFootL",
            com.ecosystemku.costumestudio.ui.defaultAnchorForCostumeZone(
                com.ecosystemku.costumestudio.ui.CostumeZone.LEG_L,
                summary
            ).partId
        )
        assertEquals("PartFootR", com.ecosystemku.costumestudio.ui.resolveTargetPartForItem(sockR, summary)?.id)
        assertEquals("PartFootL", com.ecosystemku.costumestudio.ui.resolveTargetPartForItem(mirrored, summary)?.id)

        // UI labels cover leg/knee/foot parameters cleanly
        assertEquals("Lutut Kiri Layar", com.ecosystemku.costumestudio.ui.friendlyParamName("PARAM_KNEE_R"))
        assertEquals("Kaki Kanan Layar", com.ecosystemku.costumestudio.ui.friendlyParamName("PARAM_LEG_L"))
    }

    @Test
    fun remBuiltInMotionsApplyArmOrderHandPoseAndLabels() {
        assertEquals(29, com.ecosystemku.costumestudio.data.RemBuiltInMotions.SPECS.size)

        val angry0 = com.ecosystemku.costumestudio.data.RemBuiltInMotions.buildStaticParams("angry", 0)
        assertEquals(0f, angry0["PARAM_ARM_R_ORDER"] ?: -1f, 0.0001f)
        assertEquals(0f, angry0["PARAM_ARM_L_ORDER"] ?: -1f, 0.0001f)
        assertEquals(1f, angry0["PARAM_HAND_R_07"] ?: -1f, 0.0001f)
        assertEquals(1f, angry0["PARAM_HAND_L_07"] ?: -1f, 0.0001f)
        assertEquals(0f, angry0["PARAM_HAND_R_05"] ?: -1f, 0.0001f)
        assertEquals(-1f, angry0["PARAM_MOUTH_FORM_01"] ?: 0f, 0.0001f)

        val upset0 = com.ecosystemku.costumestudio.data.RemBuiltInMotions.buildStaticParams("upset", 0)
        assertEquals(1f, upset0["PARAM_ARM_R_ORDER"] ?: -1f, 0.0001f)
        assertEquals(0f, upset0["PARAM_ARM_L_ORDER"] ?: -1f, 0.0001f)

        val clip = com.ecosystemku.costumestudio.data.MotionClip(
            id = "00_Anger_01.motion3.json",
            label = "Marah",
            fileName = "00_Anger_01.motion3.json",
            durationSec = 3f,
            loop = true,
            isIdle = false,
            isExpressionOnly = false,
            curves = mapOf(
                "PARAM_ARM_R_ORDER" to com.ecosystemku.costumestudio.data.MotionCurve(
                    floatArrayOf(0f, 1f, 0f, 3f, 1f),
                    true
                )
            ),
            staticParams = angry0
        )
        val bounds = mapOf(
            "PARAM_ARM_R_ORDER" to com.ecosystemku.costumestudio.model.ParamInfo(0, "PARAM_ARM_R_ORDER", 0f, 1f, 1f),
            "PARAM_HAND_R_07" to com.ecosystemku.costumestudio.model.ParamInfo(1, "PARAM_HAND_R_07", 0f, 1f, 0f)
        )
        val evaluated = clip.evaluateInto(0.5f, mapOf("PARAM_ARM_R_ORDER" to 1f), bounds)
        assertEquals(0f, evaluated["PARAM_ARM_R_ORDER"] ?: -1f, 0.0001f)
        assertEquals(1f, evaluated["PARAM_HAND_R_07"] ?: -1f, 0.0001f)
        assertNull(evaluated["PARAM_UNKNOWN_MISSING"])

        assertEquals("Lambaikan", com.ecosystemku.costumestudio.ui.friendlyMotionName("00_Wave_01.motion3.json"))
        assertEquals("Angguk", com.ecosystemku.costumestudio.ui.friendlyMotionName("00_Nod_01.motion3.json"))
        assertEquals("Gugup", com.ecosystemku.costumestudio.ui.friendlyMotionName("00_Nervous_01.motion3.json"))
        assertEquals("Mengantuk", com.ecosystemku.costumestudio.ui.friendlyMotionName("00_Sleepy_01.motion3.json"))
        assertEquals("Bungkuk", com.ecosystemku.costumestudio.ui.friendlyMotionName("00_Bow_01.motion3.json"))
        assertEquals("Berpikir", com.ecosystemku.costumestudio.ui.friendlyMotionName("00_Thinking_01.motion3.json"))
        assertEquals("Menjelaskan", com.ecosystemku.costumestudio.ui.friendlyMotionName("00_Explain_01.motion3.json"))
    }

    @Test
    fun backBodyZoneAnchorsBehindBodyArmsAndIsolatesOverlapAndAiParsing() {
        val frontCape = com.ecosystemku.costumestudio.ui.CostumeZone.FRONT_CAPE
        val backBody = com.ecosystemku.costumestudio.ui.CostumeZone.BACK_BODY
        val activeZones = com.ecosystemku.costumestudio.ui.CostumeZone.activeZones
        assertTrue(activeZones.contains(frontCape))
        assertTrue(activeZones.contains(backBody))
        assertTrue(
            "FRONT_CAPE must come after UPPER_BODY so front cape renders in front of torso",
            activeZones.indexOf(frontCape) > activeZones.indexOf(com.ecosystemku.costumestudio.ui.CostumeZone.UPPER_BODY)
        )
        assertEquals("Jubah Depan", frontCape.shortLabel)
        assertEquals("Jubah Belakang", backBody.shortLabel)
        assertEquals(AttachTarget.BODY_WITH_ARMS, frontCape.attachTarget)
        assertEquals(AttachTarget.BODY_WITH_ARMS, backBody.attachTarget)
        assertEquals(9, com.ecosystemku.costumestudio.ui.CostumeZone.maxId)

        // Anchors BEFORE the lowest active body/skirt/arm/leg part (ignoring hair/head/shadow/bg)
        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(1000f, 2000f, 500f, 1000f, 1f),
            parts = listOf(
                com.ecosystemku.costumestudio.model.PartInfo(index = 0, id = "PartBackHair", visible = true, meshCount = 2, minDrawOrder = 100f, maxDrawOrder = 150f),
                com.ecosystemku.costumestudio.model.PartInfo(index = 1, id = "PartShadow", visible = true, meshCount = 1, minDrawOrder = 120f, maxDrawOrder = 130f),
                com.ecosystemku.costumestudio.model.PartInfo(index = 2, id = "PartArmR", visible = true, meshCount = 2, minDrawOrder = 210f, maxDrawOrder = 520f),
                com.ecosystemku.costumestudio.model.PartInfo(index = 3, id = "PartFootR", visible = true, meshCount = 1, minDrawOrder = 290f, maxDrawOrder = 310f),
                com.ecosystemku.costumestudio.model.PartInfo(index = 4, id = "PartLowerBody", visible = true, meshCount = 2, minDrawOrder = 340f, maxDrawOrder = 420f),
                com.ecosystemku.costumestudio.model.PartInfo(index = 5, id = "PartUpperBody", visible = true, meshCount = 2, minDrawOrder = 400f, maxDrawOrder = 450f)
            ),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList(),
            resolvedAnchors = emptyMap()
        )
        val anchor = com.ecosystemku.costumestudio.ui.defaultAnchorForCostumeZone(backBody, summary)
        assertEquals(DrawAnchorSide.BEFORE, anchor.side)
        assertEquals("PartArmR", anchor.partId)
        assertEquals(208f, anchor.value, 0.001f)

        val fallbackAnchor = com.ecosystemku.costumestudio.ui.defaultAnchorForCostumeZone(backBody, null)
        assertEquals(DrawAnchorSide.EXACT, fallbackAnchor.side)
        assertEquals(180f, fallbackAnchor.value, 0.001f)

        val frontAnchor = com.ecosystemku.costumestudio.ui.defaultAnchorForCostumeZone(frontCape, summary)
        assertEquals(DrawAnchorSide.AFTER, frontAnchor.side)
        assertEquals("PartUpperBody", frontAnchor.partId)
        assertEquals(435f, frontAnchor.value, 0.001f)

        val frontFallbackAnchor = com.ecosystemku.costumestudio.ui.defaultAnchorForCostumeZone(frontCape, null)
        assertEquals(DrawAnchorSide.EXACT, frontFallbackAnchor.side)
        assertEquals(435f, frontFallbackAnchor.value, 0.001f)

        // Overlap isolation: ARM_R never spills into BACK_BODY, BACK_BODY never spills into ARM_R
        val zw = 20
        val zh = 20
        val grid = ByteArray(zw * zh) { i ->
            val x = i % zw
            if (x < 10) backBody.id else com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R.id
        }
        val armWeights = com.ecosystemku.costumestudio.ui.buildZoneWeightMap(
            grid, zw, zh, com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R.id, overlapCells = 4
        )
        val backWeights = com.ecosystemku.costumestudio.ui.buildZoneWeightMap(
            grid, zw, zh, backBody.id, overlapCells = 4
        )
        assertEquals(0f, armWeights[10 * zw + 9], 0.0001f)
        assertEquals(1f, armWeights[10 * zw + 10], 0.0001f)
        assertEquals(1f, backWeights[10 * zw + 9], 0.0001f)
        assertEquals(0f, backWeights[10 * zw + 10], 0.0001f)

        // Front/Back cape seam: BACK_BODY tucks softly behind FRONT_CAPE, while FRONT_CAPE stays crisp
        val capeSeamGrid = ByteArray(zw * zh) { i ->
            if (i % zw < 10) backBody.id else frontCape.id
        }
        val backIntoFrontWeights = com.ecosystemku.costumestudio.ui.buildZoneWeightMap(
            capeSeamGrid, zw, zh, backBody.id, overlapCells = 4
        )
        val frontIntoBackWeights = com.ecosystemku.costumestudio.ui.buildZoneWeightMap(
            capeSeamGrid, zw, zh, frontCape.id, overlapCells = 4
        )
        assertTrue(backIntoFrontWeights[10 * zw + 10] > 0.5f)
        assertEquals(0f, frontIntoBackWeights[10 * zw + 9], 0.0001f)
        assertEquals(1f, frontIntoBackWeights[10 * zw + 10], 0.0001f)

        // Arm & torso overlap never spills into SKIRT, LEG_R, LEG_L, HEAD, or FRONT_CAPE either
        for (blocked in listOf(
            com.ecosystemku.costumestudio.ui.CostumeZone.SKIRT,
            com.ecosystemku.costumestudio.ui.CostumeZone.LEG_R,
            com.ecosystemku.costumestudio.ui.CostumeZone.LEG_L,
            com.ecosystemku.costumestudio.ui.CostumeZone.HEAD,
            frontCape
        )) {
            val mixed = ByteArray(zw * zh) { i ->
                if (i % zw < 10) blocked.id else com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R.id
            }
            val w = com.ecosystemku.costumestudio.ui.buildZoneWeightMap(
                mixed, zw, zh, com.ecosystemku.costumestudio.ui.CostumeZone.ARM_R.id, overlapCells = 4
            )
            assertEquals(0f, w[10 * zw + 9], 0.0001f)
            assertEquals(1f, w[10 * zw + 10], 0.0001f)
        }

        // AI prompt & alias parsing for FRONT_CAPE / JUBAH_DEPAN and BACK_BODY / CAPE / JUBAH_BELAKANG
        val aiPrompt = com.ecosystemku.costumestudio.ai.buildCostumeZonePrompt()
        assertTrue(aiPrompt.contains("BACK_BODY"))
        assertTrue(aiPrompt.contains("FRONT_CAPE"))
        val rawAi = """
            {"zones":[
              {"zone":"CAPE","polygons":[[[50,100],[950,100],[950,950],[50,950]]]},
              {"zone":"UPPER_BODY","polygons":[[[250,350],[750,350],[750,800],[250,800]]]},
              {"zone":"JUBAH_DEPAN","polygons":[[[250,100],[750,100],[750,500],[250,500]]]}
            ]}
        """.trimIndent()
        val parsed = com.ecosystemku.costumestudio.ai.parseAiZoneDetectionJson(rawAi).getOrThrow()
        assertTrue(parsed.polygons.any { it.zone == backBody })
        assertTrue(parsed.polygons.any { it.zone == frontCape })

        // Dynamic vote arrays handle BACK_BODY (id=8) and FRONT_CAPE (id=9) without overflow
        // and prioritize FRONT_CAPE > UPPER_BODY > BACK_BODY on overlap
        val pixels = IntArray(zw * zh) { 0xFF334488.toInt() }
        val fallbackGrid = ByteArray(zw * zh) { com.ecosystemku.costumestudio.ui.CostumeZone.UPPER_BODY.id }
        val refined = com.ecosystemku.costumestudio.ui.refineAiPolygonsWithCostumeEdges(
            polygons = parsed.polygons,
            costumePreviewPixels = pixels,
            previewWidth = zw,
            previewHeight = zh,
            overlay = com.ecosystemku.costumestudio.ui.OverlayNormRect(0f, 0f, 1f, 1f),
            zoneWidth = zw,
            zoneHeight = zh,
            fallbackZoneGrid = fallbackGrid,
            boundaryBandCells = 2
        )
        assertEquals(backBody.id, refined[17 * zw + 2])
        assertEquals(com.ecosystemku.costumestudio.ui.CostumeZone.UPPER_BODY.id, refined[12 * zw + 10])
        assertEquals(frontCape.id, refined[7 * zw + 10])

        // buildFullCostumeZoneItem configures cape zones with top pivot (0.08), dense mesh, and light cloth sway
        // while keeping exact world top edge aligned with zero drift
        val meta = com.ecosystemku.costumestudio.model.TemplateRenderMeta(
            imageWidth = 1000,
            imageHeight = 1500,
            zoneWidth = zw,
            zoneHeight = zh,
            frameMinX = -500f,
            frameMinY = -750f,
            frameMaxX = 500f,
            frameMaxY = 750f,
            pixelsPerUnit = 1f,
            guidePngPath = "",
            zoneMapPath = ""
        )
        val overlay = com.ecosystemku.costumestudio.ui.OverlayNormRect(0f, 0f, 1f, 1f)
        val frontItem = com.ecosystemku.costumestudio.ui.buildFullCostumeZoneItem(
            zone = frontCape,
            itemId = "fc1",
            pngPath = "/tmp/fc1.png",
            sliceLeftPx = 200,
            sliceTopPx = 150,
            sliceWidthPx = 600,
            sliceHeightPx = 500,
            normalizedWidthPx = 600,
            normalizedHeightPx = 500,
            srcWidth = 1000,
            srcHeight = 1500,
            overlay = overlay,
            meta = meta,
            summary = summary
        )
        val exactFront = com.ecosystemku.costumestudio.ui.computeExactZoneItemTransform(
            meta, overlay, 1000, 1500, 200, 150, 600, 500, 600, 500, zone = frontCape
        )
        val hWorld = 500f * frontItem.transform.scaleY / meta.pixelsPerUnit
        assertEquals("Kostum - Jubah Depan", frontItem.name)
        assertEquals(AttachTarget.BODY_WITH_ARMS, frontItem.attachTarget)
        assertEquals(MeshPreset.DENSE, frontItem.meshPreset)
        assertEquals(PhysicsSwayPreset.LIGHT, frontItem.physicsSway)
        assertEquals(0.08f, frontItem.transform.pivotY, 1e-4f)
        assertEquals(
            exactFront.centerY - 0.5f * hWorld,
            frontItem.transform.centerY - frontItem.transform.pivotY * hWorld,
            1e-3f
        )

        val upperItem = com.ecosystemku.costumestudio.ui.buildFullCostumeZoneItem(
            zone = com.ecosystemku.costumestudio.ui.CostumeZone.UPPER_BODY,
            itemId = "ub1",
            pngPath = "/tmp/ub1.png",
            sliceLeftPx = 200,
            sliceTopPx = 150,
            sliceWidthPx = 600,
            sliceHeightPx = 500,
            normalizedWidthPx = 600,
            normalizedHeightPx = 500,
            srcWidth = 1000,
            srcHeight = 1500,
            overlay = overlay,
            meta = meta,
            summary = summary
        )
        assertEquals(AttachTarget.BODY, upperItem.attachTarget)
        assertEquals(MeshPreset.STANDARD, upperItem.meshPreset)
        assertEquals(PhysicsSwayPreset.NONE, upperItem.physicsSway)
        assertEquals(0.5f, upperItem.transform.pivotY, 1e-4f)
    }

    @Test
    fun bodyWithArmsTargetRoundtripsJsonAndResolvesBodyPart() {
        val bolero = CostumeItem(
            id = "bolero",
            name = "Bolero Bahu",
            sourcePngPath = "/tmp/bolero.png",
            attachTarget = AttachTarget.BODY_WITH_ARMS,
            drawOrderAnchor = DrawOrderAnchor(DrawAnchorSide.AFTER, "PartUpperBody", 440f)
        )
        val json = kotlinx.serialization.json.Json { encodeDefaults = true; ignoreUnknownKeys = true }
        val encoded = json.encodeToString(CostumeItem.serializer(), bolero)
        assertTrue(encoded.contains("\"BODY_WITH_ARMS\""))
        val decoded = json.decodeFromString(CostumeItem.serializer(), encoded)
        assertEquals(AttachTarget.BODY_WITH_ARMS, decoded.attachTarget)

        val upperBody = com.ecosystemku.costumestudio.model.PartInfo(
            index = 0, id = "PartUpperBody", visible = true, meshCount = 2, minDrawOrder = 400f, maxDrawOrder = 440f
        )
        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(1000f, 2000f, 500f, 1000f, 1f),
            parts = listOf(upperBody),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList(),
            resolvedAnchors = emptyMap()
        )
        assertEquals("PartUpperBody", com.ecosystemku.costumestudio.ui.resolveTargetPartForItem(bolero, summary)?.id)
        val mirrored = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(bolero, summary, "bolero_2")
        assertEquals(AttachTarget.BODY_WITH_ARMS, mirrored.attachTarget)
    }

    @Test
    fun headWithBodyTargetRoundtripsJsonAndResolvesHeadPart() {
        val hijab = CostumeItem(
            id = "hijab",
            name = "Kerudung Panjang",
            sourcePngPath = "/tmp/hijab.png",
            attachTarget = AttachTarget.HEAD_WITH_BODY,
            drawOrderAnchor = DrawOrderAnchor(DrawAnchorSide.AFTER, "PartUpperBody", 450f)
        )
        val json = kotlinx.serialization.json.Json { encodeDefaults = true; ignoreUnknownKeys = true }
        val encoded = json.encodeToString(CostumeItem.serializer(), hijab)
        assertTrue(encoded.contains("\"HEAD_WITH_BODY\""))
        val decoded = json.decodeFromString(CostumeItem.serializer(), encoded)
        assertEquals(AttachTarget.HEAD_WITH_BODY, decoded.attachTarget)

        val headPart = com.ecosystemku.costumestudio.model.PartInfo(
            index = 0, id = "PartHead", visible = true, meshCount = 2, minDrawOrder = 550f, maxDrawOrder = 600f
        )
        val upperBody = com.ecosystemku.costumestudio.model.PartInfo(
            index = 1, id = "PartUpperBody", visible = true, meshCount = 2, minDrawOrder = 400f, maxDrawOrder = 440f
        )
        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(1000f, 2000f, 500f, 1000f, 1f),
            parts = listOf(headPart, upperBody),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList(),
            resolvedAnchors = emptyMap()
        )
        assertEquals("PartHead", com.ecosystemku.costumestudio.ui.resolveTargetPartForItem(hijab, summary)?.id)
        val mirrored = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(hijab, summary, "hijab_2")
        assertEquals(AttachTarget.HEAD_WITH_BODY, mirrored.attachTarget)
    }

    @Test
    fun itemLockOpacityAndBlendModeRoundtripJson() {
        val json = kotlinx.serialization.json.Json { encodeDefaults = true; ignoreUnknownKeys = true }
        val legacyJson = """{"id":"old","name":"Old Bag","sourcePngPath":"/tmp/bag.png"}"""
        val legacyDecoded = json.decodeFromString(CostumeItem.serializer(), legacyJson)
        assertEquals(false, legacyDecoded.locked)
        assertEquals(1f, legacyDecoded.opacity, 0.0001f)
        assertEquals(com.ecosystemku.costumestudio.model.ItemBlendMode.NORMAL, legacyDecoded.blendMode)

        val prop = CostumeItem(
            id = "umbrella",
            name = "Payung Transparan",
            sourcePngPath = "/tmp/umbrella.png",
            opacity = 0.65f,
            blendMode = com.ecosystemku.costumestudio.model.ItemBlendMode.ADD,
            locked = true
        )
        val encoded = json.encodeToString(CostumeItem.serializer(), prop)
        assertTrue(encoded.contains("\"locked\":true"))
        assertTrue(encoded.contains("\"ADD\""))
        val decoded = json.decodeFromString(CostumeItem.serializer(), encoded)
        assertEquals(true, decoded.locked)
        assertEquals(0.65f, decoded.opacity, 0.0001f)
        assertEquals(com.ecosystemku.costumestudio.model.ItemBlendMode.ADD, decoded.blendMode)
    }

    @Test
    fun handPropAndCustomPivotRoundtripAndMirror() {
        val json = kotlinx.serialization.json.Json { encodeDefaults = true; ignoreUnknownKeys = true }
        val legacyJson = """{"id":"legacy","name":"Legacy","sourcePngPath":"/tmp/a.png","transform":{"centerX":10.0,"centerY":20.0}}"""
        val legacyDecoded = json.decodeFromString(CostumeItem.serializer(), legacyJson)
        assertEquals(0.5f, legacyDecoded.transform.pivotX, 0.0001f)
        assertEquals(0.5f, legacyDecoded.transform.pivotY, 0.0001f)

        val propR = CostumeItem(
            id = "umbrella_r",
            name = "Payung Kiri Layar",
            sourcePngPath = "/tmp/umbrella.png",
            attachTarget = AttachTarget.HAND_R,
            transform = ItemTransform(centerX = -80f, centerY = -120f, rotationDeg = 12f, pivotX = 0.08f, pivotY = 0.92f)
        )
        val encoded = json.encodeToString(CostumeItem.serializer(), propR)
        assertTrue(encoded.contains("\"HAND_R\""))
        assertTrue(encoded.contains("\"pivotX\""))
        val decoded = json.decodeFromString(CostumeItem.serializer(), encoded)
        assertEquals(AttachTarget.HAND_R, decoded.attachTarget)
        assertEquals(0.08f, decoded.transform.pivotX, 0.0001f)
        assertEquals(0.92f, decoded.transform.pivotY, 0.0001f)

        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(1000f, 2000f, 500f, 1000f, 1f),
            parts = listOf(
                com.ecosystemku.costumestudio.model.PartInfo(index = 0, id = "PartArmR", visible = true, meshCount = 2, minDrawOrder = 460f, maxDrawOrder = 520f),
                com.ecosystemku.costumestudio.model.PartInfo(index = 1, id = "PartArmL", visible = true, meshCount = 2, minDrawOrder = 460f, maxDrawOrder = 520f)
            ),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList(),
            resolvedAnchors = emptyMap()
        )
        assertEquals("PartArmR", com.ecosystemku.costumestudio.ui.resolveTargetPartForItem(propR, summary)?.id)
        val mirrored = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(propR, summary, "umbrella_l")
        assertEquals(AttachTarget.HAND_L, mirrored.attachTarget)
        assertEquals("PartArmL", com.ecosystemku.costumestudio.ui.resolveTargetPartForItem(mirrored, summary)?.id)
        assertEquals(0.92f, mirrored.transform.pivotX, 0.0001f)
        assertEquals(0.92f, mirrored.transform.pivotY, 0.0001f)
    }

    @Test
    fun physicsSwayPresetRoundtripsJson() {
        val json = kotlinx.serialization.json.Json { encodeDefaults = true; ignoreUnknownKeys = true }
        val legacyJson = """{"id":"old_cape","name":"Cape","sourcePngPath":"/tmp/cape.png"}"""
        val legacyDecoded = json.decodeFromString(CostumeItem.serializer(), legacyJson)
        assertEquals(com.ecosystemku.costumestudio.model.PhysicsSwayPreset.NONE, legacyDecoded.physicsSway)

        val bag = CostumeItem(
            id = "bag_sway",
            name = "Tas Ayun",
            sourcePngPath = "/tmp/bag.png",
            physicsSway = com.ecosystemku.costumestudio.model.PhysicsSwayPreset.MEDIUM
        )
        val encoded = json.encodeToString(CostumeItem.serializer(), bag)
        assertTrue(encoded.contains("\"MEDIUM\""))
        val decoded = json.decodeFromString(CostumeItem.serializer(), encoded)
        assertEquals(com.ecosystemku.costumestudio.model.PhysicsSwayPreset.MEDIUM, decoded.physicsSway)
    }

    @Test
    fun whiteBackgroundRemoverClearsOuterAndTappedGapWhileProtectingWhiteInsideOutline() {
        val w = 24
        val h = 24
        val bg = 0xFFFEFEFE.toInt() // slightly off-white AI background
        val outline = 0xFF202025.toInt()
        val whiteShirt = 0xFFFFFFFF.toInt()
        val halo = 0xFFDCDCE0.toInt()

        val pixels = IntArray(w * h) { bg }

        // Draw closed dark rectangle (shirt) from x=4..11, y=4..19 filled with pure white inside
        for (y in 4..19) {
            for (x in 4..11) {
                val isBorder = x == 4 || x == 11 || y == 4 || y == 19
                pixels[y * w + x] = if (isBorder) outline else whiteShirt
            }
        }
        // Add a soft anti-aliased light-gray halo pixel right outside the left outline
        pixels[10 * w + 3] = halo

        // Draw a second closed dark box (enclosed white gap between arm & torso) from x=14..20, y=6..16
        for (y in 6..16) {
            for (x in 14..20) {
                val isBorder = x == 14 || x == 20 || y == 6 || y == 16
                pixels[y * w + x] = if (isBorder) outline else bg
            }
        }

        assertTrue(com.ecosystemku.costumestudio.ui.hasOpaqueWhiteBorder(pixels, w, h))

        // Disabled mode leaves pixels untouched
        val unchanged = com.ecosystemku.costumestudio.ui.removeWhiteBackgroundArgb(
            pixels,
            w,
            h,
            com.ecosystemku.costumestudio.ui.WhiteBgRemovalConfig(enabled = false)
        )
        assertEquals(bg, unchanged[0])

        // Enabled without tap seeds: outer bg cleared, shirt inside protected, enclosed gap still opaque
        val pass1 = com.ecosystemku.costumestudio.ui.removeWhiteBackgroundArgb(
            pixels,
            w,
            h,
            com.ecosystemku.costumestudio.ui.WhiteBgRemovalConfig(enabled = true, tolerance = 34)
        )
        assertEquals(pixels.size, pass1.size) // 0px resize/crop
        assertEquals(0, (pass1[0] ushr 24) and 0xFF) // outer corner transparent
        assertEquals(255, (pass1[10 * w + 7] ushr 24) and 0xFF) // white shirt protected
        assertEquals(255, (pass1[10 * w + 17] ushr 24) and 0xFF) // enclosed gap untouched yet
        assertTrue(((pass1[10 * w + 3] ushr 24) and 0xFF) < 255) // white halo pixel feathered/cleared

        // Enabled with tap seed inside enclosed gap (x=17, y=11)
        val pass2 = com.ecosystemku.costumestudio.ui.removeWhiteBackgroundArgb(
            pixels,
            w,
            h,
            com.ecosystemku.costumestudio.ui.WhiteBgRemovalConfig(
                enabled = true,
                tolerance = 34,
                extraSeeds = listOf(17f / (w - 1).toFloat() to 11f / (h - 1).toFloat())
            )
        )
        assertEquals(0, (pass2[10 * w + 17] ushr 24) and 0xFF) // enclosed gap cleared!
        assertEquals(255, (pass2[10 * w + 7] ushr 24) and 0xFF) // white shirt still protected!
    }

    @Test
    fun autoAlignToGuideRecoversShrinkAndAnchorsFeetDespiteCrown() {
        val w = 100
        val h = 100
        val guide = IntArray(w * h)
        // Guide silhouette (bare Rem A-Pose): x=12..87 (width=76), y=18..89 (height=72, bottom=90)
        for (y in 18..89) {
            for (x in 12..87) {
                guide[y * w + x] = 0xFF3366AA.toInt()
            }
        }

        // Costume shrank by ~4% width (width=73 -> x=15..87 shifted +1.5px right)
        // and shifted bottom up slightly (bottom=86 instead of 90) PLUS has a tall crown (y=10..85)
        val costume = IntArray(w * h)
        for (y in 10..85) {
            for (x in 15..87) {
                costume[y * w + x] = 0xFFAA6633.toInt()
            }
        }

        val aligned = com.ecosystemku.costumestudio.ui.computeAutoAlignToGuide(
            costumePixels = costume,
            costumeWidth = w,
            costumeHeight = h,
            guidePixels = guide,
            guideWidth = w,
            guideHeight = h,
            imageWidth = w,
            imageHeight = h,
            templateWidth = w,
            templateHeight = h
        )
        assertTrue(aligned != null)
        // Recovers width scale ~76 / 73 = 1.041 despite taller crown!
        assertEquals(76f / 73f, aligned!!.scale, 0.01f)

        val ov = com.ecosystemku.costumestudio.ui.computeOverlayNormRect(w, h, w, h, aligned)
        // Horizontal center and bottom shoe line match guide accurately
        val cCx = ov.left + (51.5f / 100f) * ov.width
        val cBot = ov.top + (86f / 100f) * ov.height
        assertEquals(50f / 100f, cCx, 0.005f)
        assertEquals(90f / 100f, cBot, 0.005f)
    }

    @Test
    fun legacyProjectJsonWithoutRecolorRulesDecodesAndRoundtrips() {
        val json = kotlinx.serialization.json.Json { encodeDefaults = true; ignoreUnknownKeys = true }
        val legacyJson = """{"id":"legacy_r","name":"Legacy","baseModelDir":"/tmp/m"}"""
        val legacy = json.decodeFromString(CostumeProject.serializer(), legacyJson)
        assertTrue(legacy.recolorRules.isEmpty())

        val rule = com.ecosystemku.costumestudio.model.RecolorRule(
            id = "eye_l",
            label = "Mata Kiri Layar",
            presetKind = com.ecosystemku.costumestudio.model.RecolorPresetKind.EYE_LEFT_SCREEN,
            targetMeshIds = listOf("eye_iris_combined"),
            sideFilter = com.ecosystemku.costumestudio.model.ScreenSide.LEFT_SCREEN,
            mode = com.ecosystemku.costumestudio.model.RecolorMode.COLORIZE,
            targetHueDeg = 120f,
            targetSaturation = 0.7f,
            minSaturation = 0.14f,
            minLightness = 0.06f,
            maxLightness = 0.92f,
            linkedToRuleId = "hair_1"
        )
        val project = legacy.copy(recolorRules = listOf(rule))
        val encoded = json.encodeToString(CostumeProject.serializer(), project)
        assertTrue(encoded.contains("\"EYE_LEFT_SCREEN\""))
        assertTrue(encoded.contains("\"LEFT_SCREEN\""))
        assertTrue(encoded.contains("\"linkedToRuleId\":\"hair_1\""))
        val decoded = json.decodeFromString(CostumeProject.serializer(), encoded)
        assertEquals(listOf(rule), decoded.recolorRules)
    }

    @Test
    fun duplicateProjectPreservesRecolorRules() {
        val root = createTempDir(prefix = "recolor_dup")
        try {
            val repo = ProjectRepository(root)
            val rule = com.ecosystemku.costumestudio.model.RecolorRule(
                id = "hair",
                label = "Rambut",
                presetKind = com.ecosystemku.costumestudio.model.RecolorPresetKind.HAIR,
                targetMeshIds = listOf("hair_front"),
                mode = com.ecosystemku.costumestudio.model.RecolorMode.COLORIZE,
                targetHueDeg = 32f,
                targetSaturation = 0.65f,
                minSaturation = 0.05f,
                minLightness = 0.08f,
                maxLightness = 0.94f
            )
            val src = repo.saveProject(
                CostumeProject(
                    id = "src1",
                    name = "Asal",
                    baseModelDir = File(root, "src1/base_model").absolutePath,
                    recolorRules = listOf(rule)
                )
            )
            val dup = repo.duplicateProject(src.id, "Salinan")
            assertTrue(dup != null)
            assertEquals(listOf(rule), dup!!.recolorRules)
        } finally {
            root.deleteRecursively()
        }
    }

    @Test
    fun parseRecolorRgbaPacketDecodesLittleEndianHeaderAndRejectsTruncated() {
        val buf = java.nio.ByteBuffer.allocate(8 + 8).order(java.nio.ByteOrder.LITTLE_ENDIAN)
        buf.putInt(2)
        buf.putInt(1)
        buf.put(byteArrayOf(10, 20, 30, 255.toByte(), 40, 50, 60, 255.toByte()))
        val parsed = com.ecosystemku.costumestudio.core.RecolorRgbaDecoder.parse(buf.array())
        assertTrue(parsed != null)
        assertEquals(2, parsed!!.width)
        assertEquals(1, parsed.height)
        assertEquals(8, parsed.rgba.size)
        assertEquals(10.toByte(), parsed.rgba[0])
        assertEquals(60.toByte(), parsed.rgba[6])

        assertEquals(null, com.ecosystemku.costumestudio.core.RecolorRgbaDecoder.parse(buf.array().copyOf(12)))
    }

    @Test
    fun unlinkDependentRulesDetachesBrowsWhenHairDisabledOrRemoved() {
        val hair = com.ecosystemku.costumestudio.model.RecolorRule(
            id = "hair",
            label = "Rambut",
            presetKind = com.ecosystemku.costumestudio.model.RecolorPresetKind.HAIR,
            mode = com.ecosystemku.costumestudio.model.RecolorMode.COLORIZE,
            targetHueDeg = 35f,
            targetSaturation = 0.72f
        )
        val brows = com.ecosystemku.costumestudio.model.RecolorRule(
            id = "brows",
            label = "Alis",
            presetKind = com.ecosystemku.costumestudio.model.RecolorPresetKind.BROWS,
            linkedToRuleId = "hair"
        )
        val skin = com.ecosystemku.costumestudio.model.RecolorRule(
            id = "skin",
            label = "Kulit",
            presetKind = com.ecosystemku.costumestudio.model.RecolorPresetKind.SKIN,
            linkedToRuleId = "other"
        )
        val updatedColorize = com.ecosystemku.costumestudio.ui.unlinkDependentRules(
            listOf(hair, brows, skin),
            "hair"
        )
        val detachedC = updatedColorize.find { it.id == "brows" }!!
        assertNull(detachedC.linkedToRuleId)
        assertEquals(com.ecosystemku.costumestudio.model.RecolorMode.COLORIZE, detachedC.mode)
        assertEquals(35f, detachedC.targetHueDeg, 0.001f)
        assertEquals(0.72f, detachedC.targetSaturation, 0.001f)
        assertEquals("other", updatedColorize.find { it.id == "skin" }!!.linkedToRuleId)

        // SHIFT parent preserves sampled dominant HSL on unlink
        val hairShift = hair.copy(mode = com.ecosystemku.costumestudio.model.RecolorMode.SHIFT, hueShiftDeg = 120f)
        val updatedShift = com.ecosystemku.costumestudio.ui.unlinkDependentRules(
            listOf(hairShift, brows),
            "hair",
            sampledParentHsl = com.ecosystemku.costumestudio.core.DominantHsl(336f, 0.65f, 0.48f)
        )
        val detachedS = updatedShift.find { it.id == "brows" }!!
        assertNull(detachedS.linkedToRuleId)
        assertEquals(com.ecosystemku.costumestudio.model.RecolorMode.COLORIZE, detachedS.mode)
        assertEquals(336f, detachedS.targetHueDeg, 0.001f)
        assertEquals(0.65f, detachedS.targetSaturation, 0.001f)
    }

    @Test
    fun buildPresetRuleUsesSuggestionsAndDefaultHslRanges() {
        val suggestions = com.ecosystemku.costumestudio.model.RecolorSuggestions(
            hair = com.ecosystemku.costumestudio.model.RecolorTargetSuggestion(meshIds = listOf("hair_a")),
            eyeLeftScreen = com.ecosystemku.costumestudio.model.RecolorTargetSuggestion(
                meshIds = listOf("eye_both"),
                sideFilter = com.ecosystemku.costumestudio.model.ScreenSide.LEFT_SCREEN
            ),
            brows = com.ecosystemku.costumestudio.model.RecolorTargetSuggestion(meshIds = listOf("brow_a")),
            skin = com.ecosystemku.costumestudio.model.RecolorTargetSuggestion(meshIds = listOf("skin_a"))
        )
        val hair = com.ecosystemku.costumestudio.ui.buildPresetRecolorRule(
            com.ecosystemku.costumestudio.model.RecolorPresetKind.HAIR, suggestions
        )
        assertEquals(0.94f, hair.maxLightness, 0.0001f)
        assertEquals(listOf("hair_a"), hair.targetMeshIds)

        val eyeL = com.ecosystemku.costumestudio.ui.buildPresetRecolorRule(
            com.ecosystemku.costumestudio.model.RecolorPresetKind.EYE_LEFT_SCREEN, suggestions
        )
        assertEquals(0.92f, eyeL.maxLightness, 0.0001f)
        assertEquals(com.ecosystemku.costumestudio.model.ScreenSide.LEFT_SCREEN, eyeL.sideFilter)

        val brows = com.ecosystemku.costumestudio.ui.buildPresetRecolorRule(
            com.ecosystemku.costumestudio.model.RecolorPresetKind.BROWS, suggestions
        )
        assertEquals(com.ecosystemku.costumestudio.model.RecolorMode.SHIFT, brows.mode)
        assertEquals(0.95f, brows.maxLightness, 0.0001f)

        val skin = com.ecosystemku.costumestudio.ui.buildPresetRecolorRule(
            com.ecosystemku.costumestudio.model.RecolorPresetKind.SKIN, suggestions
        )
        assertEquals(0.97f, skin.maxLightness, 0.0001f)
    }

    @Test
    fun targetMeshPickerReflectsAncestorPartsAndAvoidsSpuriousExclusions() {
        val checkedUnderPart = com.ecosystemku.costumestudio.ui.tabs.computeEffectiveMeshChecked(
            meshId = "m1", inSelectedPart = true, selectedMeshes = emptySet(), excludedMeshes = emptySet()
        )
        assertTrue(checkedUnderPart)

        // Unchecking a mesh NOT under any selected part must NOT blacklist it
        val (sel1, exc1) = com.ecosystemku.costumestudio.ui.tabs.toggleTargetMeshSelection(
            meshId = "m2", inSelectedPart = false, turnOn = false, selectedMeshes = setOf("m2"), excludedMeshes = emptySet()
        )
        assertTrue(sel1.isEmpty())
        assertTrue(exc1.isEmpty())

        // Unchecking a mesh under a selected part adds it to excludedMeshes
        val (sel2, exc2) = com.ecosystemku.costumestudio.ui.tabs.toggleTargetMeshSelection(
            meshId = "m1", inSelectedPart = true, turnOn = false, selectedMeshes = emptySet(), excludedMeshes = emptySet()
        )
        assertTrue(sel2.isEmpty())
        assertEquals(setOf("m1"), exc2)

        // Re-checking removes it from excludedMeshes without duplicating in selectedMeshes
        val (sel3, exc3) = com.ecosystemku.costumestudio.ui.tabs.toggleTargetMeshSelection(
            meshId = "m1", inSelectedPart = true, turnOn = true, selectedMeshes = sel2, excludedMeshes = exc2
        )
        assertTrue(sel3.isEmpty())
        assertTrue(exc3.isEmpty())
    }

    @Test
    fun toggleSplitEyesPreservesManualTargetsAndFilters() {
        val manualBoth = com.ecosystemku.costumestudio.model.RecolorRule(
            id = "eyes_both",
            label = "Mata",
            presetKind = com.ecosystemku.costumestudio.model.RecolorPresetKind.EYES_BOTH,
            targetMeshIds = listOf("custom_iris"),
            minSaturation = 0.25f,
            maxLightness = 0.88f,
            edgeExpandPx = 2,
            protectSharedUv = false,
            mode = com.ecosystemku.costumestudio.model.RecolorMode.COLORIZE,
            targetHueDeg = 140f,
            targetSaturation = 0.7f
        )
        val split = com.ecosystemku.costumestudio.ui.toggleSplitEyesRules(
            listOf(manualBoth),
            com.ecosystemku.costumestudio.model.RecolorSuggestions()
        )
        val left = split.find { it.presetKind == com.ecosystemku.costumestudio.model.RecolorPresetKind.EYE_LEFT_SCREEN }!!
        val right = split.find { it.presetKind == com.ecosystemku.costumestudio.model.RecolorPresetKind.EYE_RIGHT_SCREEN }!!
        assertEquals(listOf("custom_iris"), left.targetMeshIds)
        assertEquals(com.ecosystemku.costumestudio.model.ScreenSide.LEFT_SCREEN, left.sideFilter)
        assertEquals(0.25f, left.minSaturation, 0.0001f)
        assertEquals(0.88f, left.maxLightness, 0.0001f)
        assertEquals(2, left.edgeExpandPx)
        assertFalse(left.protectSharedUv)
        assertEquals(com.ecosystemku.costumestudio.model.ScreenSide.RIGHT_SCREEN, right.sideFilter)

        val merged = com.ecosystemku.costumestudio.ui.toggleSplitEyesRules(
            listOf(
                left.copy(targetMeshIds = listOf("iris_r")),
                right.copy(targetMeshIds = listOf("iris_l"))
            ),
            com.ecosystemku.costumestudio.model.RecolorSuggestions()
        )
        val both = merged.single()
        assertEquals(listOf("iris_r", "iris_l"), both.targetMeshIds)
        assertNull(both.sideFilter)
    }

    @Test
    fun legacyProjectJsonWithoutHeadShapeDecodesNullAndRoundtrips() {
        val json = kotlinx.serialization.json.Json { ignoreUnknownKeys = true; encodeDefaults = true }
        val legacyJson = """{"id":"old_p","name":"Old","baseModelDir":"/tmp/m"}"""
        val legacy = json.decodeFromString(CostumeProject.serializer(), legacyJson)
        assertNull(legacy.headShape)

        val adj = com.ecosystemku.costumestudio.model.HeadShapeAdjustments(
            earPreset = com.ecosystemku.costumestudio.model.EarShapePreset.ELF_POINTED,
            earScaleX = 1.15f,
            earScaleY = 1.25f,
            earTipPull = 0.65f,
            earAngleDeg = -8f,
            browOffsetY = 12f,
            browAngleDeg = 6f,
            browThicknessScale = 1.2f
        )
        val project = legacy.copy(headShape = adj)
        val encoded = json.encodeToString(CostumeProject.serializer(), project)
        assertTrue(encoded.contains("\"earPreset\":\"ELF_POINTED\""))
        val decoded = json.decodeFromString(CostumeProject.serializer(), encoded)
        assertEquals(adj, decoded.headShape)

        val browTarget = json.encodeToString(AttachTarget.serializer(), AttachTarget.BROW_R)
        assertEquals("\"BROW_R\"", browTarget)
    }

    @Test
    fun mirrorCostumeItemSwapsBrowRAndBrowLAndPreservesEarBasePivot() {
        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(2000f, 2000f, 1000f, 1000f, 1f),
            parts = listOf(
                com.ecosystemku.costumestudio.model.PartInfo(0, "PartHead", null, true, 2, 500f, 520f),
                com.ecosystemku.costumestudio.model.PartInfo(1, "PartEyebrow", 0, true, 2, 580f, 590f)
            ),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList()
        )
        val earLeft = CostumeItem(
            id = "e1",
            name = "Telinga (Kiri)",
            sourcePngPath = "/tmp/ear.png",
            transform = ItemTransform(
                centerX = -120f,
                centerY = -400f,
                scaleX = 0.6f,
                scaleY = 0.6f,
                rotationDeg = 12f,
                pivotX = 0.9f,
                pivotY = 0.7f
            ),
            attachTarget = AttachTarget.HEAD
        )
        val earRight = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(earLeft, summary, "e2")
        assertEquals("Telinga (Kanan)", earRight.name)
        assertEquals(120f, earRight.transform.centerX, 0.001f)
        assertEquals(-12f, earRight.transform.rotationDeg, 0.001f)
        assertEquals(0.1f, earRight.transform.pivotX, 0.001f)
        assertEquals(0.7f, earRight.transform.pivotY, 0.001f)
        assertTrue(earRight.mirrorX)

        val browLeft = CostumeItem(
            id = "b1",
            name = "Alis (Kiri)",
            sourcePngPath = "/tmp/brow.png",
            attachTarget = AttachTarget.BROW_R
        )
        val browRight = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(browLeft, summary, "b2")
        assertEquals(AttachTarget.BROW_L, browRight.attachTarget)
        assertEquals("Alis (Kanan)", browRight.name)
        val backLeft = com.ecosystemku.costumestudio.ui.mirrorCostumeItem(browRight, summary, "b3")
        assertEquals(AttachTarget.BROW_R, backLeft.attachTarget)
    }

    @Test
    fun headSwapPresetBuilderMapsScreenLeftAndRightCorrectly() {
        val parts = listOf(
            com.ecosystemku.costumestudio.model.PartInfo(0, "PartHead", null, true, 1, 500f, 520f, 0f, -400f, 200f, 220f),
            com.ecosystemku.costumestudio.model.PartInfo(1, "PartFrontHair", 0, true, 1, 620f, 640f, 0f, -420f, 220f, 240f),
            com.ecosystemku.costumestudio.model.PartInfo(2, "PartBackHair", 0, true, 1, 180f, 220f, 0f, -380f, 260f, 360f),
            com.ecosystemku.costumestudio.model.PartInfo(3, "PartEyebrow", 0, true, 2, 580f, 590f, 0f, -430f, 120f, 25f)
        )
        val meshes = listOf(
            com.ecosystemku.costumestudio.model.ArtMeshInfo(0, "ArtMesh_FrontA", 1, 630f, true),
            com.ecosystemku.costumestudio.model.ArtMeshInfo(1, "ArtMesh_BackA", 2, 200f, true)
        )
        val caps = com.ecosystemku.costumestudio.model.HeadShapeCapabilities(
            earRMeshIds = listOf("ear_r"),
            earLMeshIds = listOf("ear_l"),
            browRMeshIds = listOf("brow_r"),
            browLMeshIds = listOf("brow_l"),
            hairMeshIds = listOf("ArtMesh_FrontA", "ArtMesh_BackA"),
            supportsEarDeform = true,
            supportsBrowOffset = true
        )
        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(1000f, 2000f, 500f, 1000f, 1f),
            parts = parts,
            meshes = meshes,
            deformers = emptyList(),
            parameters = emptyList(),
            headShapeCapabilities = caps
        )

        val bangs = com.ecosystemku.costumestudio.ui.buildHeadSwapCostumeItem(
            com.ecosystemku.costumestudio.ui.HeadSwapSlot.HAIR_BANGS, "h1", "/tmp/b.png", 200, 200, summary
        )
        assertEquals(AttachTarget.HEAD, bangs.attachTarget)
        assertEquals(DrawAnchorSide.AFTER, bangs.drawOrderAnchor.side)
        assertEquals("PartFrontHair", bangs.drawOrderAnchor.partId)
        assertEquals(com.ecosystemku.costumestudio.model.PhysicsSwayPreset.LIGHT, bangs.physicsSway)

        val backHair = com.ecosystemku.costumestudio.ui.buildHeadSwapCostumeItem(
            com.ecosystemku.costumestudio.ui.HeadSwapSlot.HAIR_BACK, "h2", "/tmp/bk.png", 200, 300, summary
        )
        assertEquals(AttachTarget.HEAD_WITH_BODY, backHair.attachTarget)
        assertEquals(DrawAnchorSide.BEFORE, backHair.drawOrderAnchor.side)
        assertEquals("PartBackHair", backHair.drawOrderAnchor.partId)

        val browLeft = com.ecosystemku.costumestudio.ui.buildHeadSwapCostumeItem(
            com.ecosystemku.costumestudio.ui.HeadSwapSlot.BROW_LEFT_SCREEN, "bl", "/tmp/bl.png", 80, 20, summary
        )
        assertEquals(AttachTarget.BROW_R, browLeft.attachTarget)
        assertTrue(browLeft.transform.centerX < 0f)

        val earLeft = com.ecosystemku.costumestudio.ui.buildHeadSwapCostumeItem(
            com.ecosystemku.costumestudio.ui.HeadSwapSlot.EAR_LEFT_SCREEN, "el", "/tmp/el.png", 80, 120, summary
        )
        assertEquals(0.9f, earLeft.transform.pivotX, 0.001f)
        assertEquals(0.7f, earLeft.transform.pivotY, 0.001f)

        assertEquals(
            listOf("ArtMesh_FrontA"),
            com.ecosystemku.costumestudio.ui.resolveHeadSwapAutoHideMeshIds(
                com.ecosystemku.costumestudio.ui.HeadSwapSlot.HAIR_BANGS, summary
            )
        )
        assertEquals(
            listOf("ear_r"),
            com.ecosystemku.costumestudio.ui.resolveHeadSwapAutoHideMeshIds(
                com.ecosystemku.costumestudio.ui.HeadSwapSlot.EAR_LEFT_SCREEN, summary
            )
        )
        assertEquals(
            listOf("brow_l"),
            com.ecosystemku.costumestudio.ui.resolveHeadSwapAutoHideMeshIds(
                com.ecosystemku.costumestudio.ui.HeadSwapSlot.BROW_RIGHT_SCREEN, summary
            )
        )
    }

    @Test
    fun headSwapPartFilterAndNormalizedBrowRangeWorkCorrectly() {
        assertTrue(com.ecosystemku.costumestudio.ui.isHeadSwapPartId("PartFrontHair"))
        assertTrue(com.ecosystemku.costumestudio.ui.isHeadSwapPartId("PartEyebrow"))
        assertTrue(com.ecosystemku.costumestudio.ui.isHeadSwapPartId("PartEarR"))
        assertFalse(com.ecosystemku.costumestudio.ui.isHeadSwapPartId("PartFootwear"))
        assertFalse(com.ecosystemku.costumestudio.ui.isHeadSwapPartId("PartEarring"))
        assertFalse(com.ecosystemku.costumestudio.ui.isHeadSwapPartId("PartTear"))
        assertFalse(com.ecosystemku.costumestudio.ui.isHeadSwapPartId("PartHeart"))
        assertFalse(com.ecosystemku.costumestudio.ui.isHeadSwapPartId("PartHeadgear"))

        val normSummary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(2f, 2f, 1f, 1f, 1000f),
            parts = listOf(
                com.ecosystemku.costumestudio.model.PartInfo(0, "PartHead", null, true, 1, 500f, 520f, 0f, 0f, 0.4f, 0.4f)
            ),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList()
        )
        val maxNorm = com.ecosystemku.costumestudio.ui.computeMaxBrowOffsetY(normSummary)
        assertTrue("Expected small range on normalized Cubism model, got $maxNorm", maxNorm < 0.2f && maxNorm >= 0.05f)
        assertEquals("Tinggi Alis: +0.05", com.ecosystemku.costumestudio.ui.formatBrowOffsetLabel(0.05f, maxNorm))
        assertEquals("Tinggi Alis: +12", com.ecosystemku.costumestudio.ui.formatBrowOffsetLabel(12f, 60f))
    }

    @Test
    fun headSwapBasePromptsCoverAllSlotsWithMatchingEarOrientation() {
        com.ecosystemku.costumestudio.ui.HeadSwapSlot.entries.forEach { slot ->
            val prompt = com.ecosystemku.costumestudio.ui.buildHeadSwapBasePrompt(slot)
            assertTrue("Prompt for $slot must not be blank", prompt.isNotBlank())
            assertTrue("Prompt for $slot should specify background", prompt.contains("#FFFFFF"))
            assertTrue("Prompt for $slot should specify flat 2D", prompt.contains("Flat 2D front view"))
            assertTrue("Prompt for $slot should preserve dimensions", prompt.contains("original image dimensions"))
            assertTrue("Prompt for $slot should specify cel shading", prompt.contains("2-step anime cel shading"))
            assertFalse("Prompt for $slot must not leak collar", prompt.contains("collar", ignoreCase = true))
            assertFalse("Prompt for $slot must not leak sleeve", prompt.contains("sleeve", ignoreCase = true))
            assertFalse("Prompt for $slot must not leak ruffle", prompt.contains("ruffle", ignoreCase = true))
        }
        val earLeft = com.ecosystemku.costumestudio.ui.buildHeadSwapBasePrompt(
            com.ecosystemku.costumestudio.ui.HeadSwapSlot.EAR_LEFT_SCREEN
        )
        assertTrue(earLeft.contains("points LEFT"))
        assertTrue(earLeft.contains("RIGHT edge"))

        val earRight = com.ecosystemku.costumestudio.ui.buildHeadSwapBasePrompt(
            com.ecosystemku.costumestudio.ui.HeadSwapSlot.EAR_RIGHT_SCREEN
        )
        assertTrue(earRight.contains("points RIGHT"))
        assertTrue(earRight.contains("LEFT edge"))
    }

    @Test
    fun headSplitterExtractsHairAndEarsIndependentlyWithoutOverlapBleed() {
        val zw = 40
        val zh = 40
        val empty = com.ecosystemku.costumestudio.ui.createEmptyHeadZoneGrid(zw, zh)
        assertEquals(zw * zh, empty.size)
        assertTrue(empty.all { it == com.ecosystemku.costumestudio.ui.HeadSplitZone.SKIP.id })

        val meta = com.ecosystemku.costumestudio.model.TemplateRenderMeta(
            imageWidth = 1000,
            imageHeight = 1000,
            zoneWidth = zw,
            zoneHeight = zh,
            frameMinX = -100f,
            frameMinY = -100f,
            frameMaxX = 100f,
            frameMaxY = 100f,
            pixelsPerUnit = 5f,
            guidePngPath = "",
            zoneMapPath = ""
        )
        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(200f, 200f, 100f, 100f, 5f),
            parts = listOf(
                com.ecosystemku.costumestudio.model.PartInfo(0, "PartHead", null, true, 1, 400f, 500f, 0f, 0f, 100f, 110f),
                com.ecosystemku.costumestudio.model.PartInfo(1, "PartEyebrow", 0, true, 2, 550f, 560f, 0f, -10f, 60f, 16f),
                com.ecosystemku.costumestudio.model.PartInfo(2, "PartFrontHair", 0, true, 1, 600f, 650f, 0f, -20f, 100f, 80f)
            ),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList()
        )

        val preset = com.ecosystemku.costumestudio.ui.buildDefaultHeadZoneGrid(zw, zh, meta, summary)
        // Center face/eyes area stays SKIP; top bangs, flanks, ears, brows, and bottom-outer back hair are populated
        assertEquals(com.ecosystemku.costumestudio.ui.HeadSplitZone.SKIP.id, preset[25 * zw + 20])
        assertEquals(com.ecosystemku.costumestudio.ui.HeadSplitZone.HAIR_BACK.id, preset[38 * zw + 2])
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.HAIR_BANGS.id))
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.HAIR_SIDE.id))
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.EAR_LEFT_SCREEN.id))
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.EAR_RIGHT_SCREEN.id))
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.BROW_LEFT_SCREEN.id))
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.BROW_RIGHT_SCREEN.id))

        // Weight map: hair expands into adjacent hair, NEVER into SKIP or ear/brow
        val grid = com.ecosystemku.costumestudio.ui.createEmptyHeadZoneGrid(10, 10)
        for (y in 0 until 10) {
            for (x in 0 until 10) {
                grid[y * 10 + x] = when {
                    x < 4 -> com.ecosystemku.costumestudio.ui.HeadSplitZone.HAIR_BANGS.id
                    x in 4..6 -> com.ecosystemku.costumestudio.ui.HeadSplitZone.HAIR_SIDE.id
                    x == 7 -> com.ecosystemku.costumestudio.ui.HeadSplitZone.EAR_RIGHT_SCREEN.id
                    else -> com.ecosystemku.costumestudio.ui.HeadSplitZone.SKIP.id
                }
            }
        }
        val bangsWeights = com.ecosystemku.costumestudio.ui.buildHeadZoneWeightMap(
            grid, 10, 10, com.ecosystemku.costumestudio.ui.HeadSplitZone.HAIR_BANGS.id, overlapCells = 2
        )
        assertTrue("Bangs should blend into adjacent side hair", bangsWeights[5 * 10 + 4] > 0f)
        assertEquals("Bangs must not bleed into ear", 0f, bangsWeights[5 * 10 + 7], 1e-5f)
        assertEquals("Bangs must not bleed into SKIP", 0f, bangsWeights[5 * 10 + 9], 1e-5f)

        val earWeights = com.ecosystemku.costumestudio.ui.buildHeadZoneWeightMap(
            grid, 10, 10, com.ecosystemku.costumestudio.ui.HeadSplitZone.EAR_RIGHT_SCREEN.id, overlapCells = 3
        )
        assertEquals("Ear must stay hard-isolated from adjacent hair", 0f, earWeights[5 * 10 + 6], 1e-5f)
        assertEquals(1f, earWeights[5 * 10 + 7], 1e-5f)

        // Extract slice & verify pivot-preserving model-space alignment
        val srcW = 100
        val srcH = 100
        val srcPx = IntArray(srcW * srcH)
        for (y in 20 until 50) {
            for (x in 10 until 30) {
                srcPx[y * srcW + x] = 0xFFFF8844.toInt()
            }
        }
        val sliceGrid = com.ecosystemku.costumestudio.ui.createEmptyHeadZoneGrid(10, 10)
        for (y in 2 until 5) {
            for (x in 1 until 3) {
                sliceGrid[y * 10 + x] = com.ecosystemku.costumestudio.ui.HeadSplitZone.EAR_LEFT_SCREEN.id
            }
        }
        val overlay = com.ecosystemku.costumestudio.ui.computeOverlayNormRect(
            srcW, srcH, meta.imageWidth, meta.imageHeight, com.ecosystemku.costumestudio.ui.FullCostumeAlignment()
        )
        val slice = com.ecosystemku.costumestudio.ui.extractHeadZoneSlice(
            srcPx, srcW, srcH, sliceGrid, 10, 10, overlay,
            com.ecosystemku.costumestudio.ui.HeadSplitZone.EAR_LEFT_SCREEN, overlapCells = 0
        )!!
        assertTrue(slice.opaquePixelCount > 100)

        val item = com.ecosystemku.costumestudio.ui.buildHeadSplitCostumeItem(
            zone = com.ecosystemku.costumestudio.ui.HeadSplitZone.EAR_LEFT_SCREEN,
            itemId = "ear1",
            pngPath = "/tmp/ear1.png",
            sliceLeftPx = slice.leftPx,
            sliceTopPx = slice.topPx,
            sliceWidthPx = slice.widthPx,
            sliceHeightPx = slice.heightPx,
            normalizedWidthPx = slice.widthPx,
            normalizedHeightPx = slice.heightPx,
            srcWidth = srcW,
            srcHeight = srcH,
            overlay = overlay,
            meta = meta,
            summary = summary
        )
        val exact = com.ecosystemku.costumestudio.ui.computeExactZoneItemTransform(
            meta, overlay, srcW, srcH, slice.leftPx, slice.topPx, slice.widthPx, slice.heightPx,
            slice.widthPx, slice.heightPx, zone = null
        )
        val wWorld = slice.widthPx.toFloat() * item.transform.scaleX / meta.pixelsPerUnit
        val hWorld = slice.heightPx.toFloat() * item.transform.scaleY / meta.pixelsPerUnit
        // Verify rendered left/top edges match exact unshifted bounds even with ear base pivot (0.9, 0.7)
        assertEquals(0.9f, item.transform.pivotX, 1e-4f)
        assertEquals(0.7f, item.transform.pivotY, 1e-4f)
        val exactLeft = exact.centerX - 0.5f * wWorld
        val exactTop = exact.centerY - 0.5f * hWorld
        assertEquals(exactLeft, item.transform.centerX - item.transform.pivotX * wWorld, 1e-3f)
        assertEquals(exactTop, item.transform.centerY - item.transform.pivotY * hWorld, 1e-3f)
        assertEquals(com.ecosystemku.costumestudio.model.AttachTarget.HEAD, item.attachTarget)
        assertEquals(com.ecosystemku.costumestudio.model.PhysicsSwayPreset.NONE, item.physicsSway)
    }

    @Test
    fun headSplitterAutoSelectsFullBodyGuideForPortraitLongHairImages() {
        assertFalse(com.ecosystemku.costumestudio.ui.shouldUseFullBodyHeadGuide(1664, 1664))
        assertFalse(com.ecosystemku.costumestudio.ui.shouldUseFullBodyHeadGuide(2048, 1664))
        assertFalse(com.ecosystemku.costumestudio.ui.shouldUseFullBodyHeadGuide(0, 2496))
        assertTrue(com.ecosystemku.costumestudio.ui.shouldUseFullBodyHeadGuide(1664, 2496))
        assertTrue(com.ecosystemku.costumestudio.ui.shouldUseFullBodyHeadGuide(1024, 1536))

        // Full Karakter (1664x2496) frame keeps long back hair space below head while leaving inner face SKIP
        val zw = 40
        val zh = 60
        val meta = com.ecosystemku.costumestudio.model.TemplateRenderMeta(
            imageWidth = 1664,
            imageHeight = 2496,
            zoneWidth = zw,
            zoneHeight = zh,
            frameMinX = -400f,
            frameMinY = -600f,
            frameMaxX = 400f,
            frameMaxY = 600f,
            pixelsPerUnit = 1f,
            guidePngPath = "",
            zoneMapPath = ""
        )
        val summary = com.ecosystemku.costumestudio.model.ModelSummary(
            canvas = com.ecosystemku.costumestudio.model.CanvasSummary(800f, 1200f, 400f, 600f, 1f),
            parts = listOf(
                com.ecosystemku.costumestudio.model.PartInfo(0, "PartHead", null, true, 1, 400f, 500f, 0f, -380f, 220f, 240f),
                com.ecosystemku.costumestudio.model.PartInfo(1, "PartEyebrow", 0, true, 2, 550f, 560f, 0f, -400f, 120f, 30f)
            ),
            meshes = emptyList(),
            deformers = emptyList(),
            parameters = emptyList()
        )
        val preset = com.ecosystemku.costumestudio.ui.buildDefaultHeadZoneGrid(zw, zh, meta, summary)
        // Waist/lower-back area stays mapped to HAIR_BACK so long hair isn't truncated
        assertEquals(com.ecosystemku.costumestudio.ui.HeadSplitZone.HAIR_BACK.id, preset[35 * zw + 20])
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.HAIR_BANGS.id))
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.HAIR_SIDE.id))
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.EAR_LEFT_SCREEN.id))
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.EAR_RIGHT_SCREEN.id))
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.BROW_LEFT_SCREEN.id))
        assertTrue(preset.contains(com.ecosystemku.costumestudio.ui.HeadSplitZone.BROW_RIGHT_SCREEN.id))
    }
}







