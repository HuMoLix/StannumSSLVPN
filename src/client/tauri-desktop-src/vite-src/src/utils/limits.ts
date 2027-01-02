export const INFINITE_DURATION_THRESHOLD_DAYS = 1000 * 365;
export const INFINITE_TRAFFIC_THRESHOLD_BYTES = 1000 * 1024 ** 4;

export function isInfiniteDurationDays(days: number): boolean {
  return days > INFINITE_DURATION_THRESHOLD_DAYS;
}

export function isInfiniteTrafficBytes(bytes: number): boolean {
  return bytes > INFINITE_TRAFFIC_THRESHOLD_BYTES;
}

export function formatMaxDevices(max: number): string {
  return max === 0 ? '∞' : String(max);
}

export function formatSignedBytes(bytes: number): string {
  const neg = bytes < 0;
  const abs = Math.abs(bytes);
  const sign = neg ? '-' : '';
  if (abs >= 1024 ** 5) return `${sign}${(abs / 1024 ** 5).toFixed(2)} PB`;
  if (abs >= 1024 ** 4) return `${sign}${(abs / 1024 ** 4).toFixed(2)} TB`;
  if (abs >= 1024 ** 3) return `${sign}${(abs / 1024 ** 3).toFixed(1)} GB`;
  if (abs >= 1024 ** 2) return `${sign}${(abs / 1024 ** 2).toFixed(1)} MB`;
  return `${sign}${(abs / 1024).toFixed(0)} KB`;
}
