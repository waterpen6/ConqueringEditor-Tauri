

export function alignAreaIdTextureRows(data: Uint8Array, width: number, height: number): Uint8Array {
  const rowBytes = width * 2;
  const stride = Math.ceil(rowBytes / 4) * 4;
  if (stride === rowBytes) return data;
  const aligned = new Uint8Array(stride * height);
  for (let row = 0; row < height; row += 1) {
    aligned.set(data.subarray(row * rowBytes, (row + 1) * rowBytes), row * stride);
  }
  return aligned;
}
