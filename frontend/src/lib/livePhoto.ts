/**
 * Extracts the embedded MP4 motion clip from an Android / Google / Xiaomi / Huawei
 * Motion Photo JPEG (MVIMG_*.jpg, PXL_*.MP.jpg, etc.).
 * Returns null for ordinary still JPEG / PNG / WebP files.
 */
export async function extractMotionPhotoFromJpeg(
  file: File
): Promise<{ coverFile: File; videoFile: File } | null> {
  const isJpeg =
    file.type === 'image/jpeg' || /\.(jpe?g)$/i.test(file.name)
  if (!isJpeg || file.size < 16 * 1024) {
    return null
  }

  const buffer = await file.arrayBuffer()
  const bytes = new Uint8Array(buffer)
  // Must start with JPEG SOI (FF D8)
  if (bytes.length < 256 || bytes[0] !== 0xff || bytes[1] !== 0xd8) {
    return null
  }

  const mp4Offset = findEmbeddedMp4Offset(bytes)
  if (mp4Offset === null) {
    return null
  }

  const coverBytes = bytes.slice(0, mp4Offset)
  const videoBytes = bytes.slice(mp4Offset)
  if (coverBytes.length < 4096 || videoBytes.length < 4096) {
    return null
  }

  const stem = file.name.replace(/\.[^.]+$/, '') || 'live-photo'
  const coverFile = new File([coverBytes], `${stem}-cover.jpg`, {
    type: 'image/jpeg'
  })
  const videoFile = new File([videoBytes], `${stem}-motion.mp4`, {
    type: 'video/mp4'
  })
  return { coverFile, videoFile }
}

function findEmbeddedMp4Offset(bytes: Uint8Array): number | null {
  // Scan for ISO BMFF 'ftyp' box header: [4-byte big-endian size]['f','t','y','p'][4-byte brand]
  const limit = bytes.length - 16
  for (let i = 128; i < limit; i += 1) {
    if (
      bytes[i + 4] === 0x66 && // f
      bytes[i + 5] === 0x74 && // t
      bytes[i + 6] === 0x79 && // y
      bytes[i + 7] === 0x70    // p
    ) {
      const boxSize =
        ((bytes[i] << 24) |
          (bytes[i + 1] << 16) |
          (bytes[i + 2] << 8) |
          bytes[i + 3]) >>>
        0
      if (boxSize < 16 || boxSize > 128 || i + boxSize > bytes.length) {
        continue
      }
      // Verify 4-char major brand is printable ASCII (e.g. mp42, isom, qt  , M4V )
      let printable = true
      for (let b = 8; b < 12; b += 1) {
        const ch = bytes[i + b]
        if (ch < 0x20 || ch > 0x7e) {
          printable = false
          break
        }
      }
      if (!printable) continue
      // Verify there is enough remaining data for an actual MP4 clip (>= 4 KB)
      if (bytes.length - i >= 4096) {
        return i
      }
    }
  }
  return null
}
