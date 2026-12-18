/** A photo no wider than 1920 pixels, as a JPG, so the page loads quickly. Smaller files go as they are. */
export async function shrink(file) {
  const WIDTH = 1920
  try {
    const bitmap = await createImageBitmap(file)
    if (bitmap.width <= WIDTH && file.size <= 1024 * 1024) return file
    const scale = Math.min(1, WIDTH / bitmap.width)
    const canvas = document.createElement('canvas')
    canvas.width = Math.round(bitmap.width * scale)
    canvas.height = Math.round(bitmap.height * scale)
    canvas.getContext('2d').drawImage(bitmap, 0, 0, canvas.width, canvas.height)
    const blob = await new Promise((done) => canvas.toBlob(done, 'image/jpeg', 0.85))
    return blob && blob.size < file.size ? new File([blob], 'photo.jpg', { type: 'image/jpeg' }) : file
  } catch {
    return file
  }
}
