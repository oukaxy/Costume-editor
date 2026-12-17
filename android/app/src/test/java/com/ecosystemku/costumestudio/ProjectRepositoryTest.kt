package com.ecosystemku.costumestudio

import com.ecosystemku.costumestudio.core.FramePacketDecoder
import com.ecosystemku.costumestudio.data.ProjectRepository
import com.ecosystemku.costumestudio.model.AttachTarget
import com.ecosystemku.costumestudio.model.CostumeItem
import com.ecosystemku.costumestudio.model.ItemTransform
import com.ecosystemku.costumestudio.ui.NormalizedCropRect
import com.ecosystemku.costumestudio.ui.computeAutoTrimNormalizedFromArgb
import com.ecosystemku.costumestudio.ui.computeAutoZoomViewRect
import com.ecosystemku.costumestudio.ui.computePixelCropRect
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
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
}
